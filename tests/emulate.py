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
upper='--upper' in sys.argv or '--old-upper' in sys.argv
bridge=0x1200
strategy=0x80
allocated=False
active=[]
def conventional(seg,off,length):
    return off+length<=65536 and 0x500<=seg*16+off<=0xa0000-length
def reg(name,value=None):
    i=getattr(x,'UC_X86_REG_'+name)
    if value is None:return u.reg_read(i)
    u.reg_write(i,value)
def run(start,stop):
    u.emu_start(start,stop,count=500000000)
    assert reg('CS')*16+reg('IP')==stop,(hex(reg('IP')),hex(reg('SP')))
def pointer(seg,off):return reg(seg)*16+reg(off)
def intr(u,n,_):
    global mux,receiver,size,fail,exit_code,mux_seg,strategy,allocated,callback_seg,if_probe_hits
    a=reg('AX')
    if n==0x21:
        if a in (0x5800,0x5801) or a>>8 in (0x48,0x49):
            reg('EFLAGS',reg('EFLAGS')&~1)
            if a==0x5800:reg('AX',strategy)
            elif a==0x5801:strategy=reg('BX')
            elif a>>8==0x48:
                assert strategy==0 and not allocated and reg('BX')==191
                if '--no-low' in sys.argv:
                    reg('AX',8);reg('EFLAGS',reg('EFLAGS')|1)
                else:
                    allocated=True
                    reg('AX',bridge)
            elif reg('ES')==bridge:
                assert allocated
                allocated=False
            else:
                assert reg('ES')==0x1100
                if '--env-error' in sys.argv:
                    reg('AX',7);reg('EFLAGS',reg('EFLAGS')|1)
        elif a==0x3d00:
            assert bytes(u.mem_read(pointer('DS','DX'),11))==b'FNTEST.KEY\0'
            reg('AX',5)
            reg('EFLAGS',reg('EFLAGS')&~1)
        elif a>>8==0x3f:
            assert reg('BX')==5 and reg('CX')==33
            u.mem_write(pointer('DS','DX'),dummy)
            reg('AX',len(dummy))
            reg('EFLAGS',reg('EFLAGS')&~1)
        elif a>>8==0x3e:reg('EFLAGS',reg('EFLAGS')&~1)
        elif a==0x352f and 'mux' in globals():
            reg('ES',mux_seg);reg('BX',mux)
        elif a==0x352f:reg('ES',0x700);reg('BX',0)
        elif a>>8==0x4c:
            if reg('CS')==base>>4:
                # DOS frees blocks belonging to the exiting PSP (not on 31h).
                assert not active
                allocated=False
            exit_code=a&255
            u.emu_stop()
        elif a>>8==9:
            messages.append(bytes(u.mem_read(pointer('DS','DX'),128)).split(b'$')[0])
        elif a==0x351c:reg('ES',0x700);reg('BX',0x20)
        elif a==0x251c:globals()['tick_vector']=reg('DX')
        elif a==0x3528:reg('ES',0x700);reg('BX',0x10)
        elif a==0x2528:globals()['idle']=reg('DX')
        elif a==0x3560:reg('ES',0x800);reg('BX',0)
        elif a==0x252f:mux=reg('DX');mux_seg=reg('DS')
        elif a in (0x3100,0x3101):
            if a==0x3101:exit_code=1
            size=reg('DX')*16
            u.emu_stop()
        else:raise AssertionError(hex(a))
    elif n==0x2f and a==0xd700 and 'mux' not in globals():pass
    elif n==0x2f and a==0x1684:reg('ES',0);reg('DI',0)  # API entry query: no JLM here; DOS answers 0
    elif n==0x2f:
        if clock_step and a in (0xd7f1,0xd7f2) and next(clock_gate, True):
            now=int.from_bytes(u.mem_read(0x46c,4),'little')
            u.mem_write(0x46c,pack('<I',(now+clock_step)%0x1800b0))
        frame=pack('<HHH',reg('IP'),reg('CS'),reg('FLAGS'))
        reg('SP',reg('SP')-6)
        u.mem_write(pointer('SS','SP'),frame)
        reg('CS',mux_seg)
        reg('IP',mux)
        # A real CPU clears IF on interrupt entry; the pushed frame
        # keeps the caller's IF. Without this, nested internal calls
        # presented the live flag and the 0.4d bug passed blind.
        reg('EFLAGS',reg('EFLAGS')&~0x200)
        if launching and a==0xd7f1 and (out or '--rc8' in sys.argv or '--doswifi' in sys.argv):
            u.emu_stop()
    elif n==0x60:
        reg('EFLAGS',reg('EFLAGS')&~1)
        if a==0x201:
            if (not conventional(reg('DS'),reg('SI'),2) or
                    not conventional(reg('ES'),reg('DI'),1) or
                    ('--reject-ip' in sys.argv and active)):
                reg('DH',5);reg('EFLAGS',reg('EFLAGS')|1)
                return
            assert bytes(u.mem_read(pointer('DS','SI'),2)) == (b'\x08\x00' if active else b'\x08\x06')
            callback_seg=reg('ES')
            receiver=reg('DI')
            active.append(len(active)+1)
            reg('AX',active[-1])
        elif a==0x300:
            if '--release-error' in sys.argv:
                reg('DH',13);reg('EFLAGS',reg('EFLAGS')|1)
                return
            assert reg('BX')==active.pop()
        elif a==0x600:
            assert conventional(reg('ES'),reg('DI'),6)
            if '--reject-mac' in sys.argv or '--release-error' in sys.argv:
                reg('DH',9);reg('EFLAGS',reg('EFLAGS')|1)
                return
            u.mem_write(pointer('ES','DI'),mac)
        elif a==0x400:
            if if_probe is not None:
                assert ((reg('EFLAGS')>>9)&1)==if_probe
                if_probe_hits+=1
            assert conventional(reg('DS'),reg('SI'),reg('CX'))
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
messages=[]
launching=False
clock_gate=iter(())
clock_step=0
if_probe=None
if_probe_hits=0
fail=False
u.hook_add(UC_HOOK_INTR,intr)
u.mem_write(0x8003,b'PKT DRVR')
base=0xd0000 if upper and '--fallback' not in sys.argv else 0x20000
for name in ['CS','DS','ES','SS']:reg(name,base>>4)
reg('ESP',0xfffe)
image_path='FNUPPER.COM' if '--upper' in sys.argv else 'FNSTACK.COM'
u.mem_write(base+256,Path(image_path).read_bytes())
paras=0x500 if '--small' in sys.argv else 0x1000
u.mem_write(base+2,pack('<H',(base>>4)+paras))
if upper:u.mem_write(base+0x2c,pack('<H',0x1100))
tail=b' ' if '--freecom' in sys.argv else b''
u.mem_write(base+128,bytes([len(tail)])+tail+b'\r')
exit_code=None
u.emu_start(base+256,0,count=50000)
assert strategy==0x80
if upper and '--release-error' in sys.argv:
    assert exit_code==1 and allocated and active==[1,2] and 'mux' not in globals()
    assert size>=len(Path(image_path).read_bytes())+256 and b'Reboot' in messages[-1]
    print('PASS release failure retains callback and bridge')
    sys.exit(0)
if upper and any(k in sys.argv for k in ('--old-upper','--no-low','--reject-ip','--reject-mac','--fallback','--small','--env-error')):
    assert exit_code==1 and not allocated and not active and 'mux' not in globals()
    print('Expected install refusal:',b''.join(messages).decode().strip())
    sys.exit(0)
assert exit_code is None, (tail,exit_code,messages)
assert allocated==upper and len(active)==2
if upper:
    assert messages[0]==b'FNUPPER PSP=D000 block=1000 low=1200 err=0000\r\n',messages
    print(messages[0].decode().strip())
print('TSR paragraphs',size//16,'bytes',size)
# Resident ceiling per SPEC S5 (temporary 0xF000 since 2026-12-22).
assert size<=61440
if upper: print("UMB",size,"conventional",191*16,"total",size+191*16)
def invoke(addr,ax,interrupt=False,segment=None,flags=0x0202):
    reg('CS',segment if segment is not None else base>>4)
    reg('SS',0x5000)
    reg('AX',ax)
    frame=pack('<HH',0x100,0x6000)+(pack('<H',flags) if interrupt else b'')
    reg('ESP',0xabcd0100-len(frame))
    u.mem_write(0x50100-len(frame),frame)
    saved=[reg(n) for n in ['EBX','ECX','EDX','ESI','DS']]
    run(reg('CS')*16+addr,0x60100)
    assert reg('SS')==0x5000 and reg('ESP')==0xabcd0100
    if ax in (0,1,0xd7f0,0xd7f1):assert saved==[reg(n) for n in ['EBX','ECX','EDX','ESI','DS']]
    return reg('AX')
def inject(f,full=False):
    reg('BX',1)
    reg('CX',len(f))
    reg('DS',0x6300)
    invoke(receiver,0,segment=callback_seg)
    if full:
        assert pointer('ES','DI')==0
        return
    assert conventional(reg('ES'),reg('DI'),len(f))
    u.mem_write(pointer('ES','DI'),f)
    reg('DS',reg('ES'));reg('SI',reg('DI'))
    invoke(receiver,1,segment=callback_seg)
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

if '--timing' in sys.argv:
    # The original multiplex and BIOS handlers simply IRET.
    u.mem_write(0x7000,b'\xcf')
    u.mem_write(0x7020,b'\xcf')
    u.mem_write(0x7010,b'\xcf')
    def timing_copy(addr):
        for name in ('CS','DS','ES','SS'):reg(name,addr>>4)
        reg('ESP',0xfffe)
        reg('EFLAGS',0x202)
        u.mem_write(addr+256,Path('FNTIME.COM').read_bytes())
        u.emu_start(addr+256,0,count=100000)
    timing_copy(0x40000)
    assert mux_seg==0x4000 and 1800<size<2500 and exit_code is None,(mux_seg,size,exit_code)
    print('FNTIME requested',size,'bytes')
    # Overwrite all released memory above the retained paragraphs.
    u.mem_write(0x40000+size,b'\xcc'*(65536-size))
    def sample(seq,tick,tag=b'FNT1',idle_call=False):
        u.mem_write(0x46c,pack('<I',tick))
        if seq is not None:
            inject(frame(17,pack('!HHHH',8025,8025,16,0)+tag+pack('<I',seq)))
        reg('FS',0x1234)
        reg('ES',0x3456)
        reg('DS',0x5678)
        reg('EBX',0xabcdaaaa)
        reg('ECX',0xcafe1234)
        assert invoke(idle if idle_call else tick_vector,0x4567,True)==0x4567
        assert [reg(n) for n in ('FS','ES','DS','EBX','ECX')]==[0x1234,0x3456,0x5678,0xabcdaaaa,0xcafe1234]
    if '--train' in sys.argv:
        from timing_peer import train
        now=[0.0]
        def sleep(seconds):
            now[0]+=seconds
        def send(data):
            tag,seq=unpack('<4sI',data)
            sample(seq,100+int(now[0]*18.2),tag)
            return len(data)
        elapsed,peak=train(send,600,lambda:now[0],sleep)
        assert abs(elapsed-59.9)<1e-6 and abs(peak-0.1)<1e-6
        timing_copy(0x60000)
        assert exit_code==0 and not out
        assert [int(v,16) for v in messages[-1].split()[1:]]==[600,1,600,0,0,0,100,1190,2,0],messages
        print('PASS simulated 600-packet train',messages[-1].decode().strip())
        sys.exit(0)
    sample(1,0x1800af)
    sample(2,0x1800af)
    sample(None,0)
    sample(5,7)
    sample(4,8)
    sample(6,9,b'junk')
    sample(6,10)
    sample(7,10,idle_call=True)
    assert not out
    timing_copy(0x60000)
    assert exit_code==0 and messages[-1].startswith(b'FNT1 '),messages
    assert [int(v,16) for v in messages[-1].split()[1:]]==[6,1,7,2,1,1,0x1800af,10,7,1],messages
    print('PASS FNTIME TSR, nested dequeue, midnight, gaps, late, malformed, idle, snapshot')
    sys.exit(0)

if '--doswifi' in sys.argv:
    from doswifi import Wifi
    denied='--denied' in sys.argv
    diag='--no-diag' not in sys.argv
    server=Wifi(sys.argv[sys.argv.index('--doswifi')+1],diag)
    launching=True
    clock_step=1
    dummy=b'0'*32 if denied else b'0123456789abcdef'*2
    for name in ('CS','DS','ES','SS'):reg(name,0x4000)
    reg('ESP',0xfffe)
    u.mem_write(0x40100,Path('FNPROBE.COM').read_bytes())
    u.emu_start(0x40100,0,count=1000000)
    replies=[]
    for step in range(250):
        if exit_code is not None:break
        assert reg('CS')*16+reg('IP')==base+mux
        server.u.mem_write(0x46c,pack('<I',step))
        packets=server.step(out)
        out.clear()
        for packet in packets:
            if packet[12:14]==b'\x08\x00':
                body=packet[34+4*(packet[46]>>4):14+int.from_bytes(packet[16:18],'big')]
                if body:replies.append(body)
            saved=u.context_save()
            inject(packet)
            u.context_restore(saved)
        u.emu_start(base+mux,0,count=1000000)
    assert exit_code==int(denied or not diag),(exit_code,messages,replies)
    assert invoke(mux,0xd704,True)==0 and reg('BX')==0
    assert replies[0]==b'220 AGENTD 1.0.0-rc.8 WiFi ready\r\n'
    if denied:
        assert replies[1:]==[b'530 Authentication required\r\n']
    else:
        assert replies[1:3]==[b'200 Accepted\r\n',b'200 C:\\FNETRC8\\DATA\\\r\n']
        if diag:
            assert replies[3:]==[messages[-1]] and messages[-1].startswith(b'200 H1 ')
            counters=[int(v,16) for v in messages[-1].split()[2:]]
            assert len(counters)==13 and counters[0]==counters[1]>0 and counters[2]>0
            assert counters[4:6]==[0,0] and counters[7:9]==[0,0] and counters[11]>0
            print('FNWIFI counters',counters)
        else:assert replies[3:]==[b'550 Denied\r\n']
    print('PASS FNWIFI.COM in Unicorn', 'denied' if denied else 'DIAG' if diag else 'no DIAG')
    sys.exit(0)

if '--rc8' in sys.argv:
    import subprocess
    launching=True
    guest=0x40000
    dummy=b'0123456789abcdef'*2
    denied='--denied' in sys.argv
    saw_denial=False
    clock_step=1
    if denied:dummy=b'0'*32
    for name in ('CS','DS','ES','SS'):reg(name,guest>>4)
    reg('ESP',0xfffe)
    u.mem_write(guest+256,Path('FNPROBE.COM').read_bytes())
    with subprocess.Popen(['target/rc8.exe'],stdin=subprocess.PIPE,stdout=subprocess.PIPE) as server:
        u.emu_start(guest+256,0,count=1000000)
        for step in range(250):
            if exit_code is not None:break
            assert reg('CS')*16+reg('IP')==base+mux
            for f in out or [b'']:
                if f[12:14]==b'\x08\x06':
                    packet=mac+peer+bytes.fromhex('08060001080006040002')+peer+remote+mac+ip
                else:
                    server.stdin.write(pack('<H',len(f))+f)
                    server.stdin.flush()
                    length=unpack('<H',server.stdout.read(2))[0]
                    packet=server.stdout.read(length)
                    if b'530 Authentication required' in packet:saw_denial=True
                if packet:
                    saved=u.context_save()
                    inject(packet)
                    u.context_restore(saved)
            out.clear()
            u.emu_start(base+mux,0,count=1000000)
        server.stdin.close()
        assert server.wait(3)==0
    assert saw_denial==denied and exit_code==int(denied),(exit_code,messages,step)
    if not denied:assert messages[-1]==HEALTH
    assert invoke(mux,0xd704,True)==0 and reg('BX')==0
    print('PASS RC8 TCP/Agent, synthetic DIAG', 'denied' if denied else 'accepted')
    sys.exit(0)

if '--probe' in sys.argv:
    launching=True
    guest=0x40000
    dummy=b'0123456789abcdef'*2
    mode=sys.argv[sys.argv.index('--probe')+1]
    banner=b'220 AGENTD 1.0.0-rc.8 WiFi ready\r\n'
    script=[(b'',banner),(b'AUTH test '+dummy+b'\r\n',b'200 Accepted\r\n'),
            (b'PWD\r\n',b'200 C:\\FNETRC8\\DATA\\\r\n'),(b'HEALTH\r\n',HEALTH)]
    if mode=='banner':script=[(b'',b'220 Wrong server\r\n')]
    elif mode=='denied':script[1:]=[(script[1][0],b'530 Denied\r\n')]
    elif mode=='root':script[2:]=[(b'PWD\r\n',b'200 Wrong\r\n')]
    elif mode=='invalid':script[-1]=(b'HEALTH\r\n',HEALTH.replace(b'00000006',b'00000011'))
    elif mode=='key':dummy=b'z'*32;script=script[:1]
    else:assert mode=='ok'
    for name in ('CS','DS','ES','SS'):reg(name,guest>>4)
    reg('ESP',0xfffe)
    u.mem_write(guest+256,Path('FNPROBE.COM').read_bytes())
    u.emu_start(guest+256,0,count=1000000)
    pending=b''
    command=b''
    closed=False
    for _ in range(100):
        if exit_code is not None:break
        assert out,(hex(reg('IP')),messages)
        packet=None
        for f in out:
            if f[12:14]==b'\x08\x06':
                packet=mac+peer+bytes.fromhex('08060001080006040002')+peer+remote+mac+ip
                continue
            port,dest,seq=unpack('!HHI',f[34:42])
            assert dest==8023
            flags=f[47]
            body=f[54:14+int.from_bytes(f[16:18],'big')]
            if flags&2:
                packet=tcp(900,seq+1,18)
                remote_seq=901
                continue
            if flags&1:
                assert not script and not pending and not command
                packet=tcp(remote_seq,seq+1,17)
                closed=True
                continue
            command+=body
            if script and command==script[0][0]:
                pending=script.pop(0)[1]
                command=b''
            if pending:
                part,pending=pending[:11],pending[11:]
                packet=tcp(remote_seq,seq+len(body),24,part)
                remote_seq+=len(part)
            elif body:packet=tcp(remote_seq,seq+len(body),16)
        out.clear()
        if packet:
            saved=u.context_save()
            inject(packet)
            u.context_restore(saved)
        u.emu_start(base+mux,0,count=1000000)
    assert closed and exit_code==int(mode!='ok'),(mode,messages,exit_code)
    if mode=='ok':assert messages[-1]==HEALTH
    assert invoke(mux,0xd704,True)==0 and reg('BX')==0
    print('PASS simulated RC8 probe',mode)
    sys.exit(0)

if '--launch' in sys.argv:
    # Run the transient copy from a different PSP. Pause before each poll
    # to feed the resident packet callback outside Unicorn's interrupt hook.
    launching=True
    assert messages[-1].startswith(b'FNSTACK spike installed')
    guest=0x40000
    def launch(tail):
        global exit_code
        exit_code=None
        for name in ('CS','DS','ES','SS'):
            reg(name,guest>>4)
        reg('ESP',0xfffe)
        u.mem_write(guest+128,bytes([len(tail)])+tail+b'\r')
        u.mem_write(guest+256,Path(image_path).read_bytes())
        u.emu_start(guest+256,0,count=500000)
    def deliver(packet):
        assert exit_code is None and reg('CS')*16+reg('IP')==base+mux
        saved=u.context_save()
        out.clear()
        inject(packet)
        u.context_restore(saved)
        u.emu_start(base+mux,0,count=500000)
    for tail in (b'',b' ',b'   '):
        launch(tail)
        assert exit_code==0 and messages[-1].startswith(b'FNSTACK spike resident')
    for tail in (b'X',b' /X',b'X/T',b' /TX',b' /T X ',b' /T'+b' '*124):
        launch(tail)
        assert exit_code==1 and not out
    launch(b' /T ' if '--redirect' in sys.argv else b' /T')
    assert out[-1][12:14]==b'\x08\x06'
    deliver(mac+peer+bytes.fromhex('08060001080006040002')+peer+remote+mac+ip)
    port,dest,seq=unpack('!HHI',out[-1][34:42])
    assert dest==8023 and out[-1][47]==2
    deliver(tcp(900,seq+1,18))
    assert out[-1][54:]==b'HEALTH\r\n'
    deliver(tcp(901,seq+9,24,HEALTH))
    assert out[-1][47]==17
    deliver(tcp(901+len(HEALTH),seq+10,17))
    assert out[-1][47]==16
    payload=b'FNSTACK12345678'
    deliver(frame(17,pack('!HHHH',8024,8024,len(payload)+8,0)+payload))
    # Short Ethernet frames carry padding beyond the UDP datagram.
    echo=out[-1]
    assert echo[23]==17 and unpack('!HHH',echo[34:40])==(8024,8024,8+len(payload))
    assert echo[42:42+len(payload)]==payload and exit_code==0
    assert messages[-1].startswith(b'TCP OK and UDP echo sent')
    print('PASS install, presence, invalid argument, /T HEALTH, FIN then UDP echo')
    sys.exit(0)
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
# Ring depth is 8 since the 2026-12-22 throughput amendment: six
# more corrupt copies fill it, and the ninth arrival is refused.
for _ in range(6): inject(udp[:-1]+b'b')
inject(udp,True)
before=len(out)
poll()
assert len(out)==before
poll()
assert out[-1][42:]==data
# Drain the six queued corrupt copies (each is dropped silently at
# process time) so later scenarios start from an empty ring.
for _ in range(6):
    poll()
    assert len(out)==before+1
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
before_midnight=len(out)
u.mem_write(0x46c,pack('<I',0))
assert poll()==0 and len(out)==before_midnight
for tick in [18,56,132,284,588]:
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

def api(op,bx=0,cx=0):
    reg('DS',0x6300)
    reg('SI',0x100)
    reg('BX',bx)
    reg('CX',cx)
    return invoke(mux,0xd700+op,True)

def request(cap=1472,callback=0):
    u.mem_write(0x63100,pack('<HHHH4sHHHHI',24,0,213,0,b'\0'*4,
                            0x300,0x6300,cap,0,callback))
def deliver(data):
    inject(frame(17,pack('!HHHH',1234,213,len(data)+8,0)+data))
    poll()

assert api(1)==0 and reg('BX')&1
assert api(2,0,1)==0 and reg('BX')==1
assert api(2,0,1)==0xff0b
assert api(2,0,2)==0
assert api(4)==0 and reg('BX')==3
request()
assert api(0x10,1)==0
handle=reg('CX')
assert api(3,1)==0xff02
assert api(0x13,2,handle)==0xff04
deliver(b'first')
deliver(b'second')
deliver(b'dropped')
request(2)
assert api(0x13,1,handle)==0xff08 and u.mem_read(0x63112,2)==pack('<H',5)
request()
for data in [b'first',b'second']:
    assert api(0x13,1,handle)==0
    assert u.mem_read(0x63106,6)==pack('<H',1234)+remote
    assert u.mem_read(0x63300,len(data))==data
assert api(0x13,1,handle)==0xff06
assert api(0x11,1,handle)==0
# A real-mode far callback saves SS, attempts a forbidden close, dequeues
# once, then attempts a second receive. Finish with RETF on the TSR stack.
request(callback=0x64000100)
assert api(0x10,1)==0
new=reg('CX')
assert new!=handle and api(0x13,1,handle)==0xff04
u.mem_write(0x64100,bytes.fromhex(
    '9c 60 1e b80063 8ed8 be0001 8cd0 a30002 '
    'b811d7 cd2f a30202 b813d7 cd2f a30402 b813d7 cd2f a30602 '
    '1f 61 9d cb'))
u.mem_write(0x7010,b'\xcf')
data=b'z'*1472
inject(frame(17,pack('!HHHH',213,213,len(data)+8,0)+data))
assert u.mem_read(0x63200,8)==bytes(8)
invoke(idle,0x1234,True)
assert u.mem_read(0x63200,8)==pack('<HHHH',base>>4,0xff02,0,0xff02)
assert u.mem_read(0x63300,len(data))==data
assert api(0x11,1,new)==0 and api(3,1)==0 and api(3,2)==0
assert api(4)==0 and reg('BX')==0
print("PASS registration, FIFO, overflow, stale handles, INT28 deferred RETF, single nested dequeue")

assert api(2,0,1)==0
request()
assert api(0x10,1)==0
handle=reg('CX')
def send_udp(payload,addr=remote):
    request(len(payload))
    u.mem_write(0x63106,pack('<H',9876)+addr)
    u.mem_write(0x63300,payload)
    return api(0x12,1,handle)
u.mem_write(0x46c,pack('<I',2000))
before=len(out)
assert send_udp(b'bad',bytes([0]*4))==0xff03
assert send_udp(bytes(1473))==0xff03 and len(out)==before
assert send_udp(b'unresolved')==0xff06
assert out[-1][12:14]==b'\x08\x06'
inject(mac+peer+bytes.fromhex('08060001080006040002')+peer+remote+mac+ip)
invoke(idle,0x1234,True)
for payload in [b'',b'odd',bytes(range(256))*5+bytes(192)]:
    assert send_udp(payload)==0
    b=out[-1]
    assert b[:12]==peer+mac
    assert b[34:40]==pack('!HHH',213,9876,len(payload)+8)
    assert b[42:42+len(payload)]==payload
    assert u.mem_read(0x63112,2)==pack('<H',len(payload))
    assert ck(b[26:34]+pack('!HH',17,len(payload)+8)+b[34:42+len(payload)])==0
before=len(out)
fail=12
assert send_udp(b'loss')==0xff0a and len(out)==before+1
u.mem_write(0x46c,pack('<I',2540))
assert send_udp(b'expired')==0xff06
inject(mac+peer+bytes.fromhex('08060001080006040002')+peer+remote+mac+ip)
invoke(idle,0x1234,True)
assert send_udp(b'resolved')==0 and out[-1][34:38]==pack('!HH',213,9876)
assert api(0x11,1,handle)==0
request()
u.mem_write(0x63104,pack('<H',8025))
assert api(0x10,1)==0
handle=reg('CX')
for payload in (b'first',b'second'):
    request(len(payload))
    u.mem_write(0x63106,pack('<H',213)+remote)
    u.mem_write(0x63300,payload)
    assert api(0x12,1,handle)==0
    assert out[-1][34:38]==pack('!HH',8025,213)
print('PASS stable UDP source across ARP renewal and explicit rebind to 8025')
assert api(0x11,1,handle)==0 and api(3,1)==0
print('PASS UDP send, MTU, peer filter, ARP miss/expiry, checksum and link error')

def stream_request(n=256,wait=0):
    u.mem_write(0x63100,pack('<HHHH4sHHHHI',24,wait,0,8022,remote,
                            0x300,0x6300,n,0,0))
def segment(seq,ack,flags,data=b'',window=256):
    return frame(6,pack('!HHIIBBHHH',8022,port,seq&0xffffffff,ack,80,flags,window,0,0)+data)
def connect_stream():
    global port
    stream_request()
    assert api(0x20,2)==0xff06
    inject(mac+peer+bytes.fromhex('08060001080006040002')+peer+remote+mac+ip)
    assert api(0x20,2)==0xff06
    port,dest,seq=unpack('!HHI',out[-1][34:42])
    assert dest==8022 and out[-1][47]==2
    inject(segment(0xfffffffe,seq+1,18,window=7))
    assert api(0x20,2)==0 and out[-1][47]==16
    return reg('CX'),seq+1
assert api(2,0,2)==0
assert api(2,0,1)==0
request()
assert api(0x10,1)==0
udp_id=reg('CX')
conn,seq=connect_stream()
assert api(3,2)==0xff02
assert api(0x22,1,conn)==0xff04 and api(0x22,2,conn)==0xff06
u.mem_write(0x63300,b'abcdefgh')
assert api(0x21,2,conn)==0
assert u.mem_read(0x63112,2)==pack('<H',7) and out[-1][54:]==b'abcdefg'
assert api(0x21,2,conn)==0xff06
inject(segment(0xffffffff,seq+3,16))
assert api(0x22,2,conn)==0xff06 and out[-1][54:58]==b'defg'
retry=out[-1]
u.mem_write(0x46c,pack('<I',2560))
assert api(0x22,2,conn)==0xff06 and out[-1]==retry
deliver(b'parallel')
request()
assert api(0x13,1,udp_id)==0 and u.mem_read(0x63300,8)==b'parallel'
stream_request(3)
inject(segment(0xffffffff,seq+7,24,b'abcdef'))
assert api(0x22,2,conn)==0 and u.mem_read(0x63300,3)==b'abc'
inject(segment(0xffffffff,seq+7,24,b'abcdef'))
assert api(0x22,2,conn)==0 and u.mem_read(0x63300,3)==b'def'
assert api(0x22,2,conn)==0xff06
assert api(0x23,2,conn)==0xff06 and out[-1][47]==17
inject(segment(5,seq+8,17))
assert api(0x23,2,conn)==0
assert api(0x22,2,conn)==0xff04
conn,seq=connect_stream()
inject(segment(0xffffffff,seq,20))
assert api(0x22,2,conn)==0xff09 and api(0x23,2,conn)==0xff09
assert api(3,2)==0 and api(0x11,1,udp_id)==0 and api(3,1)==0
print('PASS public TCP open, partial ACK, retry, short I/O, wrap, concurrent UDP, FIN and RST')

def timeout(ticks):
    u.mem_write(0x63102,pack('<H',ticks))
def check_timeout(ticks):
    assert u.mem_read(0x63102,2)==pack('<H',ticks)
assert api(2,0,1)==0 and api(2,0,2)==0
request()
assert api(0x10,1)==0
ud=reg('CX')
timeout(32768)
assert api(0x13,1,ud)==0xff03
timeout(3)
clock_step=1
# Total polls exceed even the frozen-clock limit, but time advances
# every 90,001 calls. The third tick must still be the expiry point.
clock_gate=iter(([False]*90000+[True])*3)
u.mem_write(0x46c,pack('<I',0x1800af))
assert api(0x13,1,ud)==0xff07
check_timeout(3)
assert int.from_bytes(u.mem_read(0x46c,4),'little')==2
inject(frame(17,pack('!HHHH',1234,213,11,0)+b'abc'))
assert api(0x13,1,ud)==0 and u.mem_read(0x63300,3)==b'abc'
check_timeout(3)
stream_request(3,3)
u.mem_write(0x46c,pack('<I',800))
assert api(0x12,1,ud)==0xff07 and u.mem_read(0x63112,2)==bytes(2)
inject(mac+peer+bytes.fromhex('08060001080006040002')+peer+remote+mac+ip)
assert api(0x12,1,ud)==0 and out[-1][42:45]==b'abc'
check_timeout(3)
stream_request(wait=3)
assert api(0x20,2)==0xff07
check_timeout(3)
clock_step=0
conn,seq=connect_stream()
clock_step=1
stream_request(wait=4)
assert api(0x22,2,conn)==0xff07
check_timeout(4)
inject(segment(0xffffffff,seq,24,b'new',window=7))
assert api(0x22,2,conn)==0 and u.mem_read(0x63300,3)==b'new'
# v2 pipelines multiple sends while peer window remains; fill all 7 bytes to test full-window timeout.
stream_request(7,4)
assert api(0x21,2,conn)==0
assert api(0x21,2,conn)==0xff07 and u.mem_read(0x63112,2)==bytes(2)
check_timeout(4)
assert api(0x23,2,conn)==0xff07
assert api(0x22,2,conn)==0xff04 and api(3,2)==0
clock_step=0
request()
timeout(5)
assert api(0x13,1,ud)==0xff07
check_timeout(5)
assert api(0x11,1,ud)==0
print("PASS UDP and TCP waits, success, midnight, frozen clock, timeout cleanup")
# No DOS idle calls. Two game datagrams must be deferred to different ticks.
request(callback=0x64000100)
assert api(0x10,1)==0
ud=reg('CX')
u.mem_write(0x7020,b'\xcf')
def game_tick():
    reg('FS',0x1234)
    assert invoke(tick_vector,0x4567,True)==0x4567 and reg('FS')==0x1234
for msg in (b'one',b'two'):
    inject(frame(17,pack('!HHHH',1234,213,11,0)+msg))
before=len(out)
game_tick()
assert u.mem_read(0x63300,3)==b'one'
game_tick()
assert u.mem_read(0x63300,3)==b'one'
u.mem_write(0x46c,pack('<I',5000))
game_tick()
assert u.mem_read(0x63300,3)==b'two'
assert len(out)==before
# Preserve foreground ARP while repeatedly recycling the other raw slot.
inject(bytes([255])*6+peer+bytes.fromhex('08060001080006040001')+peer+remote+bytes(6)+ip)
for t,msg in enumerate([b'aaa',b'bbb'],5001):
    inject(frame(17,pack('!HHHH',1234,213,11,0)+msg))
    u.mem_write(0x46c,pack('<I',t))
    game_tick()
    # The first tick may spend its one frame pass on the queued ARP
    # request (0.4b); the datagram follows on the next distinct tick.
    u.mem_write(0x46c,pack('<I',t+100))
    game_tick()
    assert u.mem_read(0x63300,3)==msg
# Since 0.4b the queued ARP request is answered on the first tick pass
# (ARP is serviced on every pass now), not held for a foreground call.
assert len(out)==before+1 and out[-1][20:22]==bytes([0,2])
invoke(idle,0x1234,True)
assert len(out)==before+1
assert api(0x11,1,ud)==0 and api(3,1)==0
print('PASS BIOS tick scheduling, same-tick suppression, chained return and RX-only delivery')
# Window re-advertisement: a header-sized read must not advertise a tiny
# window, and a lost window-reopening ACK is re-sent at +3/+9/+18 ticks
# until receive progress cancels the schedule. The lost update is
# simulated by peer silence after the reopening ACK is emitted.
assert api(2,0,2)==0
conn,seq=connect_stream()
# Fill amount is the slot-0 RX cap (4380 under the symmetric (4380, 4096) split).
data=(bytes(range(256))*18)[:4380]
# The RX ring holds 8 frames and a poll drains one; poll after each segment.
for off in range(0,4380,1460):
    inject(segment(0xffffffff+off,seq,24,data[off:off+1460]))
    poll()
poll()
assert out[-1][48:50]==bytes(2)
stream_request(16)
assert api(0x22,2,conn)==0 and u.mem_read(0x63300,16)==data[:16]
assert out[-1][48:50]==bytes(2)
buf=bytearray()
while len(buf)<4364:
    want=min(256,4364-len(buf))
    stream_request(want)
    assert api(0x22,2,conn)==0
    got=int.from_bytes(u.mem_read(0x63112,2),'little')
    buf+=u.mem_read(0x63300,got)
assert bytes(buf)==data[16:]
assert out[-1][48:50]==pack('!H',4380)
t0=int.from_bytes(u.mem_read(0x46c,4),'little')
seen=len(out)
for due,count in ((3,1),(9,2),(18,3)):
    u.mem_write(0x46c,pack('<I',t0+due))
    poll()
    assert len(out)==seen+count and out[-1][48:50]==pack('!H',4380)
u.mem_write(0x46c,pack('<I',t0+40))
poll()
assert len(out)==seen+3
inject(segment(0xffffffff+4380,seq,24,b'12345678'))
poll()
assert out[-1][48:50]==pack('!H',4372)
seen=len(out)
u.mem_write(0x46c,pack('<I',t0+80))
poll()
assert len(out)==seen
stream_request(8)
assert api(0x22,2,conn)==0 and u.mem_read(0x63300,8)==b'12345678'
assert api(0x23,2,conn)==0xff06 and out[-1][47]==17
inject(segment(0xffffffff+4388,seq+1,17))
assert api(0x23,2,conn)==0
assert api(3,2)==0
print('PASS window suppression, bounded re-advertisement, receive-progress cancel')

# ARP starvation (0.4b): validated traffic from the peer refreshes the
# neighbor entry, foreign-source traffic does not, and an ARP reply is
# learned on a timer pass with no foreground service at all.
assert api(2,0,1)==0
# A registered callback is what arms the BIOS-tick dispatch at all;
# a bare RETF stub is enough, the sends below are what is measured.
u.mem_write(0x64100,b'\xcb')
request(callback=0x64000100)
assert api(0x10,1)==0
uh=reg('CX')
def send2(payload):
    request(len(payload))
    u.mem_write(0x63106,pack('<H',9876)+remote)
    u.mem_write(0x63300,payload)
    return api(0x12,1,uh)
arp_reply=mac+peer+bytes.fromhex('08060001080006040002')+peer+remote+mac+ip
u.mem_write(0x46c,pack('<I',10000))
inject(arp_reply)
poll()
assert send2(b'warm')==0
u.mem_write(0x46c,pack('<I',10600))
deliver(b'heartbeat')
assert send2(b'refreshed')==0
u.mem_write(0x46c,pack('<I',11200))
foreign=bytes.fromhex('020000000099')+frame(17,pack('!HHHH',1234,213,11,0)+b'notpeer')[6:]
inject(foreign)
poll()
assert send2(b'foreign')==0xff06
inject(arp_reply)
game_tick()
assert send2(b'ticklearned')==0
assert api(0x11,1,uh)==0 and api(3,1)==0
print('PASS ARP traffic refresh, foreign-source rejection, timer-pass ARP learning')


# D4 boundary latch (0.4d): during a timed TCP connect, frames the
# stack transmits from inside wait attempts (the SYN retransmits)
# must be sent under the OUTER caller's IF — unmasked when the
# external caller entered with IF=1, masked when it entered with
# IF=0 (DOOM's DPMI NetISR). The probe samples EFLAGS at the
# packet-driver send hook, inside the pass. A build that reads the
# nested attempt frame's IF (always clear — the delivering INT
# cleared it) sends the retransmits masked and fails the IF=1 arm.
# The INT 2Fh hook now also clears live IF on entry, like a CPU.
assert api(2,0,2)==0
clock_step=1
stream_request(wait=100)
u.mem_write(0x46c,pack('<I',800))
if_probe=1
if_probe_hits=0
assert api(0x20,2)==0xff07
assert if_probe_hits>0
if_probe=None
stream_request(wait=100)
u.mem_write(0x46c,pack('<I',800))
if_probe=0
if_probe_hits=0
reg('BX',2)
assert invoke(mux,0xd720,True,flags=0x0002)==0xff07
assert if_probe_hits>0
if_probe=None
clock_step=0
assert api(3,2)==0
print('PASS D4 boundary latch: wait-attempt transmissions keep the outer caller IF')
