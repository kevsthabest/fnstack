#!/bin/bash
cd /tmp/fnguest
fuser -k 10099/tcp 2>/dev/null; sleep 1
rm -f guest.log trainpeer.log
python3 trainpeer.py > trainpeer.log 2>&1 &
TPID=$!
for i in $(seq 1 10); do grep -q 'trainpeer listening' trainpeer.log 2>/dev/null && break; sleep 0.5; done
qemu-system-i386 -cpu pentium3 -machine pc -m 256 -accel tcg -display none \
  -serial file:/tmp/fnguest/guest.log \
  -netdev socket,id=n0,connect=127.0.0.1:10099 \
  -device ne2k_isa,netdev=n0,iobase=0x300,irq=9 \
  -drive file=/tmp/fnguest/guest.img,format=raw,if=floppy -boot a &
QPID=$!
for i in $(seq 1 200); do
  grep -q 'FNTIME DRYRUN END' guest.log 2>/dev/null && break
  sleep 2
done
sleep 3
kill $QPID $TPID 2>/dev/null
echo ===TRAINPEER===; cat trainpeer.log
echo ===GUEST===; cat guest.log
