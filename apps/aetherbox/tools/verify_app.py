#!/usr/bin/env python3
"""Drive the real AETHERB0X native-host protocol without a display or APK."""
import json
import struct
import subprocess
import sys


class Game:
    def __init__(self, executable):
        self.proc = subprocess.Popen(
            [executable, "serve", "4507", "box"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
        )

    def write(self, command, data=b""):
        self.proc.stdin.write(command.encode("ascii") + b"\n" + data)
        self.proc.stdin.flush()

    def read(self, length):
        data = self.proc.stdout.read(length)
        assert len(data) == length, f"short response {len(data)}/{length}"
        return data

    def line(self, command, data=b"", expect=b"OK"):
        self.write(command, data)
        reply = self.proc.stdout.readline()
        assert reply.startswith(expect), (command, reply)
        return reply

    def frame(self, request):
        self.write(request)
        magic, w, h, count = struct.unpack("<4sIII", self.read(16))
        assert magic == b"ABQ1" and (w, h) == (512, 512)
        assert 1 <= count <= 16384
        return self.read(count * 68)

    def save(self):
        self.write("SAVE")
        magic, count = struct.unpack("<4sI", self.read(8))
        assert magic == b"ABSV" and 0 < count <= 262176
        return self.read(count)

    def asset(self, command, expected):
        self.write(command)
        magic, count = struct.unpack("<4sI", self.read(8))
        assert magic == expected and 0 < count <= 2 * 1024 * 1024
        return self.read(count)

    def load(self, data, expect=b"OK"):
        return self.line(f"LOAD {len(data)}", data, expect)

    def close(self):
        if self.proc.poll() is None:
            self.proc.terminate()
        self.proc.wait(timeout=5)


def main(binary):
    g = Game(binary)
    try:
        g.write("ATLAS")
        magic, w, h, count = struct.unpack("<4sIII", g.read(16))
        assert magic == b"ABA1" and w * h * 4 == count and w <= 1024 and h <= 1024
        rgba = g.read(count)
        assert min(rgba[3::4]) < max(rgba[3::4])
        baseline = g.frame("STUDIO_FRAME 512 512")
        assert 2 in {struct.unpack_from("<I", baseline, n)[0] for n in range(64, len(baseline), 68)}
        assert b"town=1" in g.line("FOUND 512 512 196 256 human")
        assert b"town=2" in g.line("FOUND 512 512 312 256 dwarf")
        g.line("DECREE 1 2 alliance")
        assert b"creature=1" in g.line("SPAWN 512 512 256 256 0")
        assert b"Verdant Stag" in g.line("INSPECT 512 512 256 256")
        g.write("CARD 1")
        assert g.read(4) == b"ABCT"
        assert g.read(228).startswith(b"ETH1")
        g.line("TRAIT 1 1 1000")
        preserved_before_author = g.save()
        catalog = g.asset("BESTIARY_CATALOG", b"ABBC").splitlines()
        assert len(catalog) == 52 and all(line.endswith(b",card-only") for line in catalog[1:])
        assert len({line.split(b",")[0] for line in catalog[1:]}) == 11
        assert len({line.split(b",")[1] for line in catalog[1:]}) == 16
        kingdom, plan, *_ = catalog[1].decode("ascii").split(",")
        authored = f"{kingdom} {plan} 3 7"
        card = g.asset(f"AUTHOR_ETH1 {authored}", b"ABEC")
        assert len(card) == 228 and card.startswith(b"ETH1")
        assert g.asset(f"AUTHOR_ETH1 {authored}", b"ABEC") == card
        assert g.asset(f"AUTHOR_PNG {authored} 48", b"ABPN").startswith(b"\x89PNG\r\n\x1a\n")
        assert g.save() == preserved_before_author
        g.line("AFFLICT 1 1")
        assert b"calamity=1" in g.line("CALAMITY 512 512 256 304 flintskitter")
        assert b"damage_tenths=" in g.line("WARD 512 512 256 304 1")
        g.line("DRIVE 1 1 0")
        assert b"seeded=" in g.line("RUNES 512 512 196 240 8 life blinker")
        g.line("CAST 512 512 220 250 rain-halo e disk 2 gentle")
        g.line("AGE Veilrain")
        g.line("AUTO_AGES on")
        assert b"next=Some(96)" in g.line("AGE_STATUS")
        g.line("SKYFRONT rain 24 27 e 1 3")
        g.line("STEP 12")
        g.write("SOUND 360")
        magic, rate, channels, count = struct.unpack("<4sIII", g.read(16))
        assert (magic, rate, channels) == (b"ABS1",48000,2) and count == 34560
        pcm = struct.unpack(f"<{count}f", g.read(count * 4))
        assert max(map(abs, pcm)) <= 1.0 and any(pcm)
        g.write("AMBIENCE 320")
        magic, rate, channels, count = struct.unpack("<4sIII", g.read(16))
        assert (magic, rate, channels) == (b"ABS1",48000,2) and count == 30720
        assert max(map(abs, struct.unpack(f"<{count}f", g.read(count * 4)))) > 0
        oracle = json.loads(g.line("ORACLE")[3:])
        assert oracle and b"tick=12 side=64 replay_ticks_left=16372" in g.line("STATUS")
        assert g.asset("MAP_PNG 96", b"ABPN").startswith(b"\x89PNG\r\n\x1a\n")
        assert g.asset("PORTRAIT_PNG 1 64", b"ABPN").startswith(b"\x89PNG\r\n\x1a\n")
        assert len(g.asset("ORACLE_CSV", b"ABCV").splitlines()) > 2
        history = g.asset("HISTORY_CSV", b"ABCV")
        assert all(ev in history for ev in (b"age_changed", b"leader_appointed", b"alliance_decreed", b"rain_front_pulse"))
        sealed = g.save()
        last = g.frame("FRAME 512 512")  # authoritative terrain; AEGIS presentation may adapt
        damaged = sealed[:-1] + bytes([sealed[-1] ^ 1])
        g.load(damaged, b"ERR")
        assert g.save() == sealed and g.frame("FRAME 512 512") == last
        g.line("STEP")
        assert g.save() != sealed
        g.load(sealed)
        assert g.save() == sealed and g.frame("FRAME 512 512") == last
        g.line("QUIT")
        assert g.proc.wait(timeout=5) == 0
        print("AETHERB0X host protocol PASS: atlas, Vulkan packet data, two cultures, ETH1 wildlife and trait edit, timed magic, summon and native Ward, shaped rain, age, sound, choir, ORACLE, corrupt-save rejection and byte-exact reopen")
    finally:
        g.close()


if __name__ == "__main__":
    main(sys.argv[1])
