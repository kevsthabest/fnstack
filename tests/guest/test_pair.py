"""Offline checks. These never start guests or qualify a live run."""
import unittest
from pair import batch, extract, floppy, validate


class BenchTests(unittest.TestCase):
    def test_report(self):
        counters = [12, 12, 5, 1, 0, 0, 1, 0, 0, 0, 0, 3208, 0]
        def report(values):
            return ('FNSTACK spike installed. Run FNSTACK /T with peer ready.\r\n'
                    'FNSTACK spike resident (poll mode).\r\n200 H1' +
                    ''.join(f' {v:08X}' for v in values) + '\r\nPAIR-PASS\r\n')
        good = report(counters)
        self.assertEqual(validate(good), counters)
        for damaged in (good.replace('PAIR-PASS','PAIR-FAIL'), good.split('PAIR')[0],
                        good.replace('installed','failed'), good.replace('H1','H2'),
                        report(counters[:-1]), report(counters+[0]), good+good):
            with self.assertRaises(ValueError):
                validate(damaged)
        for field, value in [(0,13),(1,0),(2,0),(3,0),(4,1),(5,1),(6,17),(7,1),
                             (8,1),(11,0),(12,777601)]:
            bad = counters.copy()
            bad[field] = value
            with self.assertRaises(ValueError):
                validate(report(bad))

    def test_fat(self):
        sector = bytearray(512)
        sector[11:28] = bytes.fromhex('000201010002e000400bf0090012000200')
        sector[510:] = b'\x55\xaa'
        files = {'KERNEL.SYS':b'x'*1025, 'COMMAND.COM':b'y'*512, 'CONFIG.SYS':b'z'}
        img = floppy(sector, files)
        # FAT12 entries 2,3,4,5,6 must be 3,4,FFF,FFF,FFF.
        self.assertEqual(img[515:522], bytes.fromhex('034000ffffffff'))
        self.assertEqual(img[16896:16896+1025], files['KERNEL.SYS'])
        self.assertEqual(img[18432:18944], files['COMMAND.COM'])
        self.assertEqual(img[18944], ord('z'))
        img[515] = 2
        with self.assertRaises(ValueError):
            extract(img, 'KERNEL.SYS')
        img[5123] = 2
        with self.assertRaises(ValueError):
            extract(img, 'KERNEL.SYS')

    def test_batch(self):
        dos = batch(['FNBENCH.COM >COM1','FNLOGIN.COM >COM1'])
        self.assertEqual(dos.count(b'IF ERRORLEVEL 1 GOTO FAIL\r\n'), 3)
        self.assertIn(b'FNLOGIN.COM >COM1\r\nIF ERRORLEVEL', dos)


if __name__ == '__main__':
    unittest.main()
