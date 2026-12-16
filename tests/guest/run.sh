#!/bin/bash
# FNSTACK guest run: QEMU (ISA NE2000) + frame-level peer, self-terminating.
cd /tmp/fnguest
rm -f guest.log vpeer.log
fuser -k 10099/tcp 2>/dev/null
sleep 1
python3 vpeer.py > vpeer.log 2>&1 &
VPID=$!
for i in $(seq 1 10); do grep -q 'vpeer listening' vpeer.log && break; sleep 0.5; done
QEMU_DEVICE=${1:-ne2k_isa,netdev=n0,iobase=0x300,irq=9}
qemu-system-i386 -cpu pentium3 -machine pc -m 256 -accel tcg -display none \
  -serial file:/tmp/fnguest/guest.log \
  -netdev socket,id=n0,connect=127.0.0.1:10099 \
  -device "$QEMU_DEVICE" \
  -drive file=/tmp/fnguest/guest.img,format=raw,if=floppy -boot a &
QPID=$!
for i in $(seq 1 90); do
  sleep 2
  if grep -q 'FNSTACK GUEST TEST END' guest.log 2>/dev/null; then
    sleep 3
    break
  fi
done
sleep 2
kill $QPID $VPID 2>/dev/null
wait $QPID 2>/dev/null
echo "===VPEER==="
cat vpeer.log
echo "===GUEST==="
cat guest.log
