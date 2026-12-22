"""Build clean FAT12 boot media and run two private QEMU FreeDOS guests."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import secrets
import shutil
import socket
import struct
import subprocess
import tempfile
import time
from contextlib import ExitStack

ROOT = Path(__file__).resolve().parents[2]
PINS = {
    'FNWIFI.COM': '6d08e9fa8f6726196b4b05d3c724a7527bafe669f7ea3602d57f88e80fab8082',
    'NE2000.COM': 'f8b4cb8d1b93210045c591e23d21f8043a5397a5769e52ca68ffdadc7a85a5cd',
    'FNSTACK.COM': '011be68eed0ae279210d612c27261eb7f0464dea5207b8c8516e54cb708175fd',
    'FNPROBE.COM': '6d40b45c626258c871808b024ec670ab58ee55db8b709f8cecad50ec0341bdc1',
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def short(name):
    stem, _, ext = name.partition('.')
    return (stem.ljust(8) + ext.ljust(3)).encode('ascii')


def extract(img, name):
    # Only the standard 1.44 MiB FAT12 geometry used by the guest bench.
    if (len(img) != 1474560 or img[510:512] != b'\x55\xaa'
            or img[11:28] != bytes.fromhex('000201010002e000400bf0090012000200')
            or img[512:5120] != img[5120:9728]):
        raise ValueError('Expected a 1.44 MiB FAT12 boot floppy with matching FATs')
    for i in range(9728, 16896, 32):
        if not img[i]:
            break
        if img[i:i+11] != short(name) or img[i+11] & 0x18:
            continue
        cluster, size = struct.unpack_from('<HI', img, i+26)
        seen = set()
        data = bytearray()
        while len(data) < size:
            if cluster in seen or not 2 <= cluster <= 2848:
                raise ValueError('Bad cluster chain for ' + name)
            seen.add(cluster)
            offset = (31 + cluster)*512
            data.extend(img[offset:offset+512])
            pair = struct.unpack_from('<H', img, 512 + cluster*3//2)[0]
            cluster = pair >> 4 if cluster & 1 else pair & 0xfff
        if not size or cluster < 0xff8:
            raise ValueError('Invalid FAT12 length for ' + name)
        return bytes(data[:size])
    raise ValueError('Missing root file ' + name)


def floppy(sector, files):
    disk = bytearray(1474560)
    disk[:512] = sector
    disk[512:515] = b'\xf0\xff\xff'
    cluster = 2
    for index, (name, data) in enumerate(files.items()):
        entry = 9728 + index*32
        count = (len(data)+511)//512
        if not count or cluster+count > 2849 or index >= 224 or len(short(name)) != 11:
            raise ValueError(name)
        disk[entry:entry+11] = short(name)
        disk[entry+11] = 0x20
        struct.pack_into('<HI', disk, entry+26, cluster, len(data))
        offset = (31+cluster)*512
        disk[offset:offset+len(data)] = data
        for left in reversed(range(count)):
            pos = 512 + cluster*3//2
            value = cluster+1 if left else 0xfff
            if cluster & 1:
                value = (value << 4) | (disk[pos] & 15)
            struct.pack_into('<H', disk, pos, value)
            cluster += 1
    disk[5120:9728] = disk[512:5120]
    for name, data in files.items():
        if extract(disk, name) != data:
            raise ValueError('Readback failed: ' + name)
    return disk


def batch(commands):
    lines = ['@ECHO OFF', 'A:', 'CD \\']
    for cmd in ['NE2000.COM 0x60 9 0x300', *commands]:
        lines.extend([cmd, 'IF ERRORLEVEL 1 GOTO FAIL'])
    lines.extend(['ECHO PAIR-PASS>COM1', 'GOTO END', ':FAIL',
                  'ECHO PAIR-FAIL>COM1', ':END', ''])
    return '\r\n'.join(lines).encode('ascii')


def prepare(work, source, binaries, key):
    boot = {name: extract(source, name) for name in ('KERNEL.SYS','COMMAND.COM')}
    boot['FDCONFIG.SYS'] = b'SHELL=A:\\COMMAND.COM A:\\ /E:1024 /P=A:\\AUTOEXEC.BAT\r\n'
    boot['NE2000.COM'] = binaries['NE2000.COM']
    server = dict(boot)
    server['FNWIFI.COM'] = binaries['FNWIFI.COM']
    # RC8 checks INT 21h/AH=19h for drive C before entering DATA.
    server['AUTOEXEC.BAT'] = batch(['C:', r'CD \FNETRC8', r'A:\FNWIFI.COM C:\LEASE.CFG']).replace(
        b'PAIR-PASS', b'SERVER-STOPPED')
    client = dict(boot)
    client['FNBENCH.COM'] = binaries['FNSTACK.COM']
    client['FNLOGIN.COM'] = binaries['FNPROBE.COM']
    client['FNTEST.KEY'] = key
    client['AUTOEXEC.BAT'] = batch(['FNBENCH.COM >COM1','FNBENCH.COM >COM1','FNLOGIN.COM >COM1'])
    volume = work/'volume'
    profile = volume/'FNETRC8'
    (profile/'DATA').mkdir(parents=True)
    (profile/'DATA'/'EMPTY.TXT').write_bytes(b'RC8 bench\r\n')
    (profile/'FNPEER.CFG').write_bytes(b'ALLOW=192.0.2.2\r\n')
    (profile/'FNKEY.DAT').write_bytes(key)
    (profile/'FNJOBS.CFG').write_bytes(b'DIAG\r\n')
    (volume/'LEASE.CFG').write_bytes(b'PACKETINT 0x60\r\nIPADDR 192.0.2.1\r\nNETMASK 255.255.255.0\r\n')
    hashes = {}
    for name, files in [('server',server),('client',client)]:
        data = floppy(source[:512], files)
        (work/(name+'.img')).write_bytes(data)
        hashes[name] = digest(data)
    return hashes


def validate(log):
    lines = [s.strip() for s in log.splitlines() if s.strip()]
    if (len(lines) != 4 or lines[0] != 'FNSTACK spike installed. Run FNSTACK /T with peer ready.'
            or lines[1] != 'FNSTACK spike resident (poll mode).'
            or not re.fullmatch(r'200 H1(?: [0-9A-F]{8}){13}', lines[2])
            or lines[3] != 'PAIR-PASS'):
        raise ValueError('Incomplete or invalid client report')
    values = [int(v,16) for v in lines[2].split()[2:]]
    if (not 0 < values[1] == values[0] <= 65535 or not 0 < values[2] <= 65535
            or not 0 < values[3] <= 65535 or not 1 <= values[6] <= 16
            or any(values[k] for k in (4,5,7,8)) or not 0 < values[11] <= 65535
            or values[12] > 777600):
        raise ValueError('Unhealthy RC8 counters')
    return values


def wait_until(check, processes, limit=90):
    end = time.monotonic()+limit
    while time.monotonic() < end:
        if any(p.poll() is not None for p in processes):
            raise RuntimeError('Guest exited unexpectedly')
        if check():
            return
        time.sleep(.25)
    raise TimeoutError('Guest did not reach checkpoint')


def stop(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(4)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def run_pair(work, qemu, evidence):
    # A connected stream pair gives QEMU frame transport without a listener.
    with ExitStack() as resources:
        left, right = socket.socketpair()
        resources.enter_context(left)
        resources.enter_context(right)
        guests = []

        def launch(role, endpoint, number):
            opts = [qemu, '-cpu','pentium3','-machine','pc','-m','256','-accel','tcg',
                    '-display','none','-monitor','none','-no-reboot','-boot','a',
                    '-serial','file:'+role+'.log',
                    '-drive',f'file={role}.img,format=raw,if=floppy,snapshot=on',
                    '-netdev',f'socket,id=pair,fd={endpoint.fileno()}',
                    '-device',f'ne2k_isa,netdev=pair,iobase=0x300,irq=9,mac=52:54:00:12:34:0{number}']
            if role=='server':
                opts += ['-drive','file=fat:volume,format=raw,if=ide,snapshot=on',
                         '-qmp','unix:control,server=on,wait=off']
            process = subprocess.Popen(opts,cwd=work,pass_fds=(endpoint.fileno(),))
            resources.callback(stop,process)
            guests.append(process)
            endpoint.close()

        launch('server',left,1)
        wait_until((work/'control').exists,guests)
        monitor = resources.enter_context(socket.socket(socket.AF_UNIX))
        monitor.settimeout(5)
        monitor.connect(str(work/'control'))
        reader = resources.enter_context(monitor.makefile('rb'))
        if 'QMP' not in json.loads(reader.readline()):
            raise RuntimeError('No QMP greeting')

        def command(name, **args):
            monitor.sendall(json.dumps({'execute':name,'arguments':args}).encode()+b'\n')
            while True:
                response = json.loads(reader.readline())
                if 'event' not in response:
                    if 'return' not in response:
                        raise RuntimeError(response)
                    return

        command('qmp_capabilities')

        def ready():
            command('pmemsave',val=0xb8000,size=4000,filename='screen.bin')
            screen = (work/'screen.bin').read_bytes()[::2].decode('cp437')
            if 'FAIL service' in screen or 'PAIR-FAIL' in screen:
                raise RuntimeError('Server startup failed')
            if 'READY 8023' not in screen or 'IP 192.0.2.1  ALLOW 192.0.2.2' not in screen:
                return False
            evidence['server_ready'] = True
            return True

        try:
            wait_until(ready,guests)
        except TimeoutError as error:
            raise TimeoutError('Server never displayed RC8 READY and expected IP pair') from error
        launch('client',right,2)

        def complete():
            path = work/'client.log'
            if not path.exists():
                return False
            log = path.read_text('ascii')
            if 'PAIR-FAIL' in log:
                raise RuntimeError('Client reported failure')
            if 'PAIR-PASS' not in log:
                return False
            evidence['counters'] = validate(log)
            evidence['client_log'] = log.splitlines()
            return True

        try:
            wait_until(complete,guests)
        except TimeoutError as error:
            raise TimeoutError('Client never completed the login and HEALTH check') from error
        if (work/'server.log').read_bytes().strip():
            raise RuntimeError('Server returned to the batch file during qualification')
        evidence['result'] = 'PASS'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('boot',type=Path,help='trusted FreeDOS 1.44 MiB FAT12 floppy')
    parser.add_argument('wifi',type=Path,help='stock RC8 FNWIFI.COM')
    parser.add_argument('--driver',type=Path,help='NE2000.COM if absent from boot floppy')
    parser.add_argument('--check',action='store_true',help='build and verify media only')
    args = parser.parse_args()
    source = args.boot.read_bytes()
    binaries = {'FNWIFI.COM':args.wifi.read_bytes(),
                'NE2000.COM':args.driver.read_bytes() if args.driver else extract(source,'NE2000.COM'),
                'FNSTACK.COM':(ROOT/'FNSTACK.COM').read_bytes(),
                'FNPROBE.COM':(ROOT/'FNPROBE.COM').read_bytes()}
    for name, data in binaries.items():
        if digest(data) != PINS[name]:
            raise ValueError('Unexpected binary: '+name)
    evidence = {'boot':digest(source),'files':PINS,'result':'MEDIA ONLY'}
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        evidence['images'] = prepare(work,source,binaries,secrets.token_hex(16).encode())
        if not args.check:
            qemu = shutil.which('qemu-system-i386')
            if not qemu:
                raise RuntimeError('qemu-system-i386 required')
            evidence['qemu'] = subprocess.check_output([qemu,'--version'],text=True).splitlines()[0]
            run_pair(work,qemu,evidence)
    print(json.dumps(evidence,indent=2))


if __name__ == '__main__':
    main()
