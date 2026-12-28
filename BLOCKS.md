# Block diagrams: Leveler.WBSps.ca

Written from `blocks.json` by `tools/block_diagrams.py`; do not edit by hand. Solid lines: audio or data. Dotted lines: side chain or control.

## M406L Leveler

Read from: [rust/src/lib.rs](rust/src/lib.rs)

```mermaid
flowchart LR
    M406L__input(["INPUT"])
    M406L__chain_on{{"CHAIN ON"}}
    M406L__pre_gain[/"PRE GAIN"\]
    M406L__drive_in["DRIVE IN"]
    M406L__in_switch{{"IN"}}
    M406L__weighting["K-WEIGHTING"]
    M406L__sum(("CHANNEL SUM"))
    M406L__parts>"100 MS BLOCKS"]
    M406L__gate>"PAUSE GATE"]
    M406L__short_term>"SHORT TERM"]
    M406L__computer[["GAIN COMPUTER"]]
    M406L__smoothing[["RISE / FALL"]]
    M406L__ramp[["GAIN RAMP"]]
    M406L__gain[/"LEVELER GAIN"\]
    M406L__meter>"LOUDNESS METERS"]
    M406L__drive_out["DRIVE OUT"]
    M406L__trim_out[/"OUTPUT TRIM"\]
    M406L__output(["OUTPUT"])
    M406L__input --> M406L__chain_on
    M406L__chain_on --> M406L__pre_gain
    M406L__pre_gain --> M406L__drive_in
    M406L__drive_in --> M406L__in_switch
    M406L__in_switch --> M406L__gain
    M406L__in_switch --> M406L__weighting
    M406L__weighting --> M406L__sum
    M406L__sum --> M406L__parts
    M406L__parts --> M406L__gate
    M406L__gate --> M406L__short_term
    M406L__short_term -.-> M406L__computer
    M406L__short_term -.-> M406L__meter
    M406L__computer -.-> M406L__smoothing
    M406L__smoothing -.-> M406L__ramp
    M406L__ramp -.-> M406L__gain
    M406L__gate -.-> M406L__smoothing
    M406L__gain --> M406L__drive_out
    M406L__drive_out --> M406L__trim_out
    M406L__trim_out --> M406L__output
    M406L__chain_on --> M406L__output
```

| Block | Role | What it does | Parameters |
|---|---|---|---|
| INPUT | input | Planar audio of the flow, processed in place | – |
| CHAIN ON | switch | Insert off in the chain: the whole insert is bypassed, pre and post stage included | `racks/m406l/on` |
| PRE GAIN | gain | Host pre stage (Ward-Beck-Plugin-Core): -20 to +40 dB | `racks/m406l/pre_gain_db` |
| DRIVE IN | dynamics | Soft clip tanh(k x) / tanh(k), k = drive % / 10; none at 0 % | `racks/m406l/pre_drive` |
| IN | switch | IN out: straight through, the gain is kept | `racks/m406l/insert` |
| K-WEIGHTING | filter | BS.1770 high shelf (+4 dB, 1682 Hz) then high pass (38 Hz) on each channel | – |
| CHANNEL SUM | mixer | Sum of squares; 6 channels: LFE left out, surrounds x 1.41 | – |
| 100 MS BLOCKS | detector | Mean square of each 100 ms | – |
| PAUSE GATE | detector | Momentary (last 400 ms) under GATE (-70 to -30 LUFS): block left out and gain holds | `racks/m406l/gate_lufs` |
| SHORT TERM | detector | Mean of the last 30 blocks that passed the gate (3 s) | – |
| GAIN COMPUTER | control | TARGET (-24 to -16 LUFS) - loudness, within +/- MAX GAIN (0 to 15 dB) | `racks/m406l/target_lufs` `racks/m406l/max_gain_db` |
| RISE / FALL | control | One pole in dB, stepped each 100 ms: RISE up, FALL down (1 to 30 s) | `racks/m406l/rise_s` `racks/m406l/fall_s` |
| GAIN RAMP | control | Linear gain ramped sample by sample over the next block | – |
| LEVELER GAIN | gain | Feed-forward; same gain on every channel | – |
| LOUDNESS METERS | meter | Gain, input and output short-term LUFS, off target, HOLD | – |
| DRIVE OUT | dynamics | The same soft clip after the module | `racks/m406l/out_drive` |
| OUTPUT TRIM | gain | Host post stage: -20 to +20 dB | `racks/m406l/out_db` |
| OUTPUT | output | The flow after the insert | – |
