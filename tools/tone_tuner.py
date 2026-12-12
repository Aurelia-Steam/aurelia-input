#!/usr/bin/env python3
"""Tune Triton chime tones by ear."""

import glob
import math
import os
import struct
import tkinter as tk
from tkinter import ttk

TONE_REPORT = 0x83
SWEEP_REPORT = 0x84
PULSE_REPORT = 0x81
SIDES = {"both": 3, "left": 1, "right": 2}
NOTES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
MIN_HZ, MAX_HZ = 50, 8000
PRESETS = [("Desktop 1040", 1040), ("Gamepad 2160", 2160)]


def note_name(hz):
    # Nearest equal-tempered note, cents off.
    midi = 69 + 12 * math.log2(hz / 440)
    near = round(midi)
    cents = round((midi - near) * 100)
    return f"{NOTES[near % 12]}{near // 12 - 1} {cents:+d}c"


def controller_nodes():
    # hidraw nodes of 28de:1304 puck.
    found = []
    for dev in sorted(glob.glob("/sys/class/hidraw/hidraw*")):
        try:
            with open(os.path.join(dev, "device/uevent")) as f:
                uevent = f.read()
        except OSError:
            continue
        if "000028DE:00001304" in uevent.upper():
            found.append("/dev/" + os.path.basename(dev))
    found.sort(key=lambda p: int(p.removeprefix("/dev/hidraw")))
    return found or ["/dev/hidraw2"]


class Tuner:
    def __init__(self, root):
        self.root = root
        root.title("Triton tone tuner")
        self.hz = tk.DoubleVar(value=1040)
        self.hz_text = tk.StringVar(value="1040")
        self.note = tk.StringVar()
        self.ms = tk.IntVar(value=135)
        self.gain = tk.IntVar(value=0)
        self.lfo_hz = tk.IntVar(value=0)
        self.lfo_depth = tk.IntVar(value=0)
        self.kind = tk.StringVar(value="tone")
        self.end_hz = tk.IntVar(value=2160)
        self.click = tk.BooleanVar(value=True)
        self.click_us = tk.IntVar(value=20000)
        self.gap_ms = tk.IntVar(value=50)
        self.side = tk.StringVar(value="both")
        self.auto = tk.BooleanVar(value=True)
        nodes = controller_nodes()
        self.path = tk.StringVar(value="/dev/hidraw2" if "/dev/hidraw2" in nodes else nodes[0])
        self.status = tk.StringVar(value="ready")
        self.slots = {"Desktop": tk.StringVar(value="1040"), "Gamepad": tk.StringVar(value="2160")}
        self.build(nodes)
        self.set_hz(1040)

    def build(self, nodes):
        f = ttk.Frame(self.root, padding=12)
        f.grid(sticky="nsew")
        self.root.columnconfigure(0, weight=1)
        f.columnconfigure(1, weight=1)
        row = 0

        ttk.Label(f, text="Frequency", font=("", 11, "bold")).grid(row=row, column=0, sticky="w")
        big = ttk.Frame(f)
        big.grid(row=row, column=1, columnspan=3, sticky="w")
        e = ttk.Entry(big, textvariable=self.hz_text, width=8, font=("", 14))
        e.pack(side="left")
        e.bind("<Return>", lambda _e: self.entry_hz())
        ttk.Label(big, text="Hz", font=("", 14)).pack(side="left", padx=(4, 16))
        ttk.Label(big, textvariable=self.note, font=("", 14)).pack(side="left")
        row += 1

        self.scale = ttk.Scale(f, from_=0, to=1, orient="horizontal", length=560, command=self.slide)
        self.scale.grid(row=row, column=0, columnspan=4, sticky="ew", pady=6)
        self.scale.bind("<ButtonRelease-1>", lambda _e: self.auto.get() and self.play())
        row += 1

        steps = ttk.Frame(f)
        steps.grid(row=row, column=0, columnspan=4, pady=(0, 8))
        for label, factor in [("-oct", 0.5), ("-semi", 2 ** (-1 / 12)), ("-10c", 2 ** (-0.1 / 12)),
                              ("+10c", 2 ** (0.1 / 12)), ("+semi", 2 ** (1 / 12)), ("+oct", 2.0)]:
            ttk.Button(steps, text=label, width=6,
                       command=lambda k=factor: self.nudge_ratio(k)).pack(side="left", padx=2)
        for label, delta in [("-10", -10), ("-1", -1), ("+1", 1), ("+10", 10)]:
            ttk.Button(steps, text=label + " Hz", width=6,
                       command=lambda d=delta: self.nudge(d)).pack(side="left", padx=2)
        row += 1

        def spin(label, var, lo, hi, col, r):
            ttk.Label(f, text=label).grid(row=r, column=col, sticky="w", padx=(0, 6))
            ttk.Spinbox(f, from_=lo, to=hi, textvariable=var, width=8).grid(row=r, column=col + 1, sticky="w")

        spin("Duration ms", self.ms, 1, 5000, 0, row)
        spin("Gain dB", self.gain, -60, 20, 2, row)
        row += 1
        spin("LFO Hz", self.lfo_hz, 0, 1000, 0, row)
        spin("LFO depth", self.lfo_depth, 0, 255, 2, row)
        row += 1

        kinds = ttk.Frame(f)
        kinds.grid(row=row, column=0, columnspan=4, sticky="w", pady=4)
        ttk.Label(kinds, text="Report").pack(side="left", padx=(0, 6))
        ttk.Radiobutton(kinds, text="tone 0x83", variable=self.kind, value="tone").pack(side="left")
        ttk.Radiobutton(kinds, text="sweep 0x84 to", variable=self.kind, value="sweep").pack(side="left")
        ttk.Spinbox(kinds, from_=MIN_HZ, to=20000, textvariable=self.end_hz, width=7).pack(side="left", padx=4)
        ttk.Label(kinds, text="Hz").pack(side="left")
        row += 1

        clk = ttk.Frame(f)
        clk.grid(row=row, column=0, columnspan=4, sticky="w", pady=4)
        ttk.Checkbutton(clk, text="Click first, µs", variable=self.click).pack(side="left")
        ttk.Spinbox(clk, from_=0, to=65535, increment=1000, textvariable=self.click_us, width=7).pack(side="left", padx=4)
        ttk.Label(clk, text="gap ms").pack(side="left", padx=(8, 4))
        ttk.Spinbox(clk, from_=0, to=1000, textvariable=self.gap_ms, width=5).pack(side="left")
        ttk.Label(clk, text="Side").pack(side="left", padx=(16, 4))
        ttk.Combobox(clk, textvariable=self.side, values=list(SIDES), width=6, state="readonly").pack(side="left")
        row += 1

        dev = ttk.Frame(f)
        dev.grid(row=row, column=0, columnspan=4, sticky="w", pady=4)
        ttk.Label(dev, text="Device").pack(side="left", padx=(0, 6))
        ttk.Combobox(dev, textvariable=self.path, values=nodes, width=14).pack(side="left")
        ttk.Checkbutton(dev, text="Play on slider release", variable=self.auto).pack(side="left", padx=12)
        row += 1

        ttk.Separator(f).grid(row=row, column=0, columnspan=4, sticky="ew", pady=8)
        row += 1

        for name, var in self.slots.items():
            ttk.Label(f, text=name, font=("", 11, "bold")).grid(row=row, column=0, sticky="w")
            ttk.Label(f, textvariable=var, font=("", 11)).grid(row=row, column=1, sticky="w")
            btns = ttk.Frame(f)
            btns.grid(row=row, column=2, columnspan=2, sticky="e")
            ttk.Button(btns, text="Store current", command=lambda v=var: v.set(str(self.cur_hz()))).pack(side="left", padx=2)
            ttk.Button(btns, text="Load", command=lambda v=var: self.set_hz(float(v.get()))).pack(side="left", padx=2)
            ttk.Button(btns, text="Play", command=lambda v=var: self.play(float(v.get()))).pack(side="left", padx=2)
            row += 1

        play = ttk.Frame(f)
        play.grid(row=row, column=0, columnspan=4, pady=(10, 0))
        ttk.Button(play, text="▶ Play  (Space)", command=self.play).pack(side="left", padx=4)
        ttk.Button(play, text="A/B both slots", command=self.ab).pack(side="left", padx=4)
        row += 1
        ttk.Label(f, textvariable=self.status, foreground="#666").grid(row=row, column=0, columnspan=4, sticky="w", pady=(8, 0))

        self.root.bind("<space>", lambda _e: self.play())
        self.root.bind("<Left>", lambda _e: self.nudge(-1))
        self.root.bind("<Right>", lambda _e: self.nudge(1))
        self.root.bind("<Down>", lambda _e: self.nudge_ratio(2 ** (-1 / 12)))
        self.root.bind("<Up>", lambda _e: self.nudge_ratio(2 ** (1 / 12)))

    def cur_hz(self):
        return int(round(self.hz.get()))

    def set_hz(self, hz):
        hz = max(MIN_HZ, min(20000, hz))
        self.hz.set(hz)
        self.hz_text.set(str(int(round(hz))))
        self.note.set(note_name(hz))
        pos = math.log(min(hz, MAX_HZ) / MIN_HZ) / math.log(MAX_HZ / MIN_HZ)
        self.scale.configure(command="")
        self.scale.set(pos)
        self.scale.configure(command=self.slide)

    def slide(self, pos):
        hz = MIN_HZ * (MAX_HZ / MIN_HZ) ** float(pos)
        self.hz.set(hz)
        self.hz_text.set(str(int(round(hz))))
        self.note.set(note_name(hz))

    def entry_hz(self):
        try:
            self.set_hz(float(self.hz_text.get()))
        except ValueError:
            self.status.set("not a number")
            return
        self.play()

    def nudge(self, delta):
        self.set_hz(self.cur_hz() + delta)
        self.play()

    def nudge_ratio(self, factor):
        self.set_hz(self.hz.get() * factor)
        self.play()

    def write(self, data):
        fd = os.open(self.path.get(), os.O_WRONLY | os.O_NONBLOCK)
        try:
            os.write(fd, data)
        finally:
            os.close(fd)

    def beep(self, hz):
        side = SIDES[self.side.get()]
        hz = int(round(hz))
        if self.kind.get() == "sweep":
            data = struct.pack("<BBbHHH", SWEEP_REPORT, side, self.gain.get(),
                               self.ms.get(), hz, self.end_hz.get())
        else:
            data = struct.pack("<BBbHHHB", TONE_REPORT, side, self.gain.get(), hz,
                               self.ms.get(), self.lfo_hz.get(), self.lfo_depth.get())
        self.write(data)
        return data

    def play(self, hz=None):
        hz = self.cur_hz() if hz is None else hz
        try:
            delay = 0
            if self.click.get():
                for side in (1, 2):
                    self.write(struct.pack("<BBHHH", PULSE_REPORT, side, self.click_us.get(), 0, 1))
                delay = self.gap_ms.get()
            self.root.after(delay, lambda: self.safe_beep(hz))
        except (OSError, tk.TclError, ValueError) as err:
            self.status.set(f"error: {err}")

    def safe_beep(self, hz):
        try:
            data = self.beep(hz)
            self.status.set(f"sent {int(round(hz))} Hz ({note_name(hz)}) to {self.path.get()}: {data.hex(' ')}")
        except (OSError, tk.TclError, ValueError) as err:
            self.status.set(f"error: {err}")

    def ab(self):
        first, second = (float(v.get()) for v in self.slots.values())
        self.play(first)
        self.root.after(800, lambda: self.play(second))


def main():
    root = tk.Tk()
    Tuner(root)
    root.mainloop()


if __name__ == "__main__":
    main()
