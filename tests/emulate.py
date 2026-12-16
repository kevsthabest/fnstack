"""Execute the actual COM with mocked DOS/packet interrupts, no network."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from peer import HEALTH
from struct import pack, unpack
from unicorn import Uc, UC_ARCH_X86, UC_MODE_16, UC_HOOK_INTR
from unicorn import x86_const as x

u=Uc(UC_ARCH_X86,UC_MODE_16)
u.mem_map(0,0x100000)
def reg(name,value=None):
    i=getattr(x,'UC_X86_REG_'+name)
    if value is None:return u.reg_read(i)
    u.reg_write(i,value)
def run(start,stop):
    u.emu_start(start,stop,count=500000)
    assert reg('CS')*16+reg('IP')==stop,(hex(reg('IP')),hex(reg('SP')))
def pointer(seg,off):return reg(seg)*16+reg(off)
def intr(u,n,_):
    global mux,receiver,size,fail
    a=reg('AX')
    if n==0x21:
        if a==0x352f:reg('ES',0x700);reg('BX',0)
        elif a==0x3560:reg('ES',0x800);reg('BX',0)
        elif a==0x252f:mux=reg('DX')
        elif a==0x3100:
            size=reg('DX')*16
            u.emu_stop()
        elif a>>8!=9:raise AssertionError(hex(a))
    elif n==0x2f and a==0xd700:pass
    elif n==0x60:
        reg('EFLAGS',reg('EFLAGS')&~1)
        if a==0x201:
            receiver=reg('DI')
            reg('AX',1)
        elif a==0x600:u.mem_write(pointer('ES','DI'),mac)
        elif a==0x400:
            out.append(bytes(u.mem_read(pointer('DS','SI'),reg('CX'))))
            if fail:
                reg('DH',fail)
                reg('EFLAGS',reg('EFLAGS')|1)
                fail=False
        else:raise AssertionError(hex(a))
    else:raise AssertionError(n)
mac=bytes.fromhex('020000000002')
peer=bytes.fromhex('020000000001')
ip=bytes([192,0,2,2])
remote=bytes([192,0,2,1])
out=[]
fail=False
u.hook_add(UC_HOOK_INTR,intr)
u.mem_write(0x8003,b'PKT DRVR')
base=0x20000
for name in ['CS','DS','ES','SS']:reg(name,base>>4)
reg('ESP',0xfffe)
u.mem_write(base+256,Path('FNSTACK.COM').read_bytes())
u.emu_start(base+256,0,count=50000)
print('TSR paragraphs',size//16,'bytes',size)
assert size<=24576
def invoke(addr,ax,interrupt=False):
    reg('CS',base>>4)
    reg('SS',0x5000)
    reg('AX',ax)
    frame=pack('<HH',0x100,0x6000)+(b'\x02\x02' if interrupt else b'')
    reg('ESP',0xabcd0100-len(frame))
    u.mem_write(0x50100-len(frame),frame)
    saved=[reg(n) for n in ['EBX','ECX','EDX','ESI','DS']]
    run(base+addr,0x60100)
    assert reg('SS')==0x5000 and reg('ESP')==0xabcd0100
    if ax!=0xd700:assert saved==[reg(n) for n in ['EBX','ECX','EDX','ESI','DS']]
    return reg('AX')
def inject(f,full=False):
    reg('BX',1)
    reg('CX',len(f))
    reg('DS',0x6300)
    invoke(receiver,0)
    if full:
        assert pointer('ES','DI')==0
        return
    assert reg('ES')==base>>4
    u.mem_write(pointer('ES','DI'),f)
    reg('DS',reg('ES'));reg('SI',reg('DI'))
    invoke(receiver,1)
def poll(start=False):
    return invoke(mux,0xd7f0 if start else 0xd7f1,True)
def ck(b):
    if len(b)%2:b+=b'\0'
    s=sum(unpack('!%dH'%(len(b)//2),b))
    while s>>16:s=(s&65535)+(s>>16)
    return s^65535
def frame(proto,t):
    h=pack('!BBHHHBBH',69,0,20+len(t),0,0,64,proto,0)+remote+ip
    h=h[:10]+pack('!H',ck(h))+h[12:]
    pos=16 if proto==6 else 6
    c=ck(remote+ip+pack('!HH',proto,len(t))+t)
    return mac+peer+b'\x08\0'+h+t[:pos]+pack('!H',c)+t[pos+2:]
def tcp(seq,ack,flags,data=b''):
    return frame(6,pack('!HHIIBBHHH',8023,port,seq,ack,80,flags,1460,0,0)+data)
assert invoke(mux,0xd700,True)==0xd7ff and reg('SI')*16==size
assert poll(True)==0
assert out[-1][12:14]==b'\x08\x06'
u.mem_write(0x46c,pack('<I',19))
poll()
assert len(out)==2 and out[0]==out[1]
inject(mac+peer+bytes.fromhex('08060001080006040002')+peer+remote+mac+ip)
poll()
syn=out[-1]
assert syn[47]==2
port,_,seq=unpack('!HHI',syn[34:42])
inject(tcp(900,seq+1,18))
poll()
assert out[-1][54:]==b'HEALTH\r\n'
data=b'a'*1472
udp=frame(17,pack('!HHHH',1234,8024,len(data)+8,0)+data)
inject(udp[:-1]+b'b')
inject(udp)
inject(udp,True)
before=len(out)
poll()
assert len(out)==before
poll()
assert out[-1][42:]==data
inject(tcp(901,seq+9,24,HEALTH[:2]))
fail=12
poll()
assert out[-1]==out[-2] and out[-1][47]==16
inject(tcp(903,seq+9,24,HEALTH[2:]))
poll()
assert out[-1][47]==17
inject(tcp(901+len(HEALTH),seq+10,17))
assert poll()==1 and out[-1][47]==16
# A different driver error must not trigger a second send.
inject(tcp(901+len(HEALTH),seq+10,17))
before=len(out)
fail=5
assert poll()==2 and len(out)==before+1
print("PASS non-retryable ACK fault")
for b in out:
    if b[12:14]==b'\x08\0':
        n=int.from_bytes(b[16:18],'big')
        assert ck(b[14:34])==ck(b[26:34]+pack('!HH',b[23],n-20)+b[34:14+n])==0
print('PASS presence, far returns, ARP retry, ring full, corrupt UDP, MTU echo, TCP split response, ACK retry and FIN')

# Verify bounded failure with a silent peer, including BIOS midnight rollover.
u.mem_write(0x46c,pack('<I',0x1800af))
assert poll(True)==0
for tick in [0,40,120,280,600]:
    u.mem_write(0x46c,pack('<I',tick))
    assert poll()==0
u.mem_write(0x46c,pack('<I',1300))
assert poll()==2
print("PASS midnight and retry exhaustion")


for invalid in [b"550 Denied\r\n", HEALTH.lower(), HEALTH+b"X",
                HEALTH.replace(b"00000006",b"00000011"),
                HEALTH[:-10]+b"FFFFFFFF\r\n"]:
    assert poll(True)==0
    inject(mac+peer+bytes.fromhex('08060001080006040002')+peer+remote+mac+ip)
    poll()
    port,_,seq=unpack('!HHI',out[-1][34:42])
    inject(tcp(900,seq+1,18))
    poll()
    inject(tcp(901,seq+9,24,invalid))
    assert poll()==2
print("PASS RC8 denial, invalid syntax, oversize and out-of-range counters")
