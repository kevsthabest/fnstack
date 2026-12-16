"""RC8 FNWIFI.COM in a separate DOS/packet-driver simulation, no host network."""
from hashlib import sha256
from pathlib import Path
from struct import pack
from unicorn import Uc, UC_ARCH_X86, UC_MODE_16, UC_HOOK_INTR
from unicorn import x86_const as x


class Wifi:
    def __init__(self, path, diag=True):
        image = Path(path).read_bytes()
        digest = sha256(image).hexdigest()
        assert digest == '6d08e9fa8f6726196b4b05d3c724a7527bafe669f7ea3602d57f88e80fab8082', digest
        self.files = {
            b'LEASE.CFG': b'PACKETINT 0x60\r\nIPADDR 192.0.2.1\r\nNETMASK 255.255.255.0\r\n',
            b'FNPEER.CFG': b'ALLOW=192.0.2.2\r\n',
            b'FNJOBS.CFG': b'DIAG' if diag else b'OFF',
            b'FNKEY.DAT': b'0123456789abcdef'*2,
        }
        self.frames, self.handlers = [], []
        self.log = bytearray()
        self.u = u = Uc(UC_ARCH_X86, UC_MODE_16)
        u.mem_map(0, 0x100000)
        u.mem_write(0x8003, b'PKT DRVR')
        u.mem_write(0x20002, pack('<H', 0x9000))
        u.mem_write(0x20080, b'\x0d C:\\LEASE.CFG\r')
        u.mem_write(0x20100, image)
        for name in ('CS','DS','ES','SS'):
            self.reg(name, 0x2000)
        self.reg('SP', 0xfffe)
        self.reg('IP', 0x100)
        u.hook_add(UC_HOOK_INTR, self.intr)
        self.step([])
        assert b'READY' in self.log, self.log

    def reg(self, name, value=None):
        idx = getattr(x,'UC_X86_REG_'+name)
        if value is None:
            return self.u.reg_read(idx)
        self.u.reg_write(idx,value)

    def intr(self, u, n, _):
        r = self.reg
        a = r('AX')
        r('EFLAGS', r('EFLAGS') & ~1)
        ds = r('DS')*16
        if n==0x16 and a>>8==1:
            r('EFLAGS',r('EFLAGS') | 64)
            self.paused = True
            u.emu_stop()
        elif n==0x10:
            self.log.append(a & 255)
        elif n==0x60:
            if a==0x1ff:
                r('CH',1)
            elif a==0x201:
                self.handlers.append(r('ES')*16+r('DI'))
                r('AX',len(self.handlers))
            elif a==0x600:
                u.mem_write(r('ES')*16+r('DI'),bytes.fromhex('020000000001'))
                r('CX',6)
            elif a==0x400:
                self.frames.append(bytes(u.mem_read(ds+r('SI'),r('CX'))))
            else:
                raise AssertionError((hex(a),self.log))
        elif n==0x21:
            if a==0x3560:
                r('ES',0x800)
                r('BX',0)
            elif a==0x3d00:
                name=bytes(u.mem_read(ds+r('DX'),80)).split(b'\0')[0].split(b'\\')[-1]
                self.file=self.files[name]
                r('AX',5)
            elif a in (0x4200,0x4202):
                r('AX',len(self.file) if a==0x4202 else 0)
                r('DX',0)
            elif a>>8==0x3f:
                assert r('CX')==len(self.file)
                u.mem_write(ds+r('DX'),self.file)
                r('AX',len(self.file))
            elif a==0x1900:
                r('AX',2)
            elif a>>8 in (0x3e,0x3b):
                r('AX',0)
            else:
                raise AssertionError((hex(a),self.log))
        else:
            raise AssertionError((hex(n),hex(a)))

    def deliver(self, f):
        u,r=self.u,self.reg
        saved=u.context_save()
        handle=1 if f[12:14]==b'\x08\x06' else 2
        for phase in (0,1):
            r('AX',phase)
            r('BX',handle)
            r('CX',len(f))
            r('SS',0x5000)
            r('ESP',0xabcd00fc)
            u.mem_write(0x500fc,pack('<HH',0x100,0x6000))
            r('CS',0x2000)
            u.emu_start(self.handlers[handle-1],0x60100,count=50000)
            assert r('CS')==0x6000 and r('IP')==0x100 and r('ESP')==0xabcd0100
            if not phase:
                assert r('ES')==0x3000
                u.mem_write(r('ES')*16+r('DI'),f)
                r('DS',r('ES'))
                r('SI',r('DI'))
        u.context_restore(saved)

    def step(self, frames):
        for f in frames:
            self.deliver(f)
        self.frames=[]
        self.paused=False
        self.u.emu_start(self.reg('CS')*16+self.reg('IP'),0,count=3000000)
        assert self.paused, self.log
        return self.frames

