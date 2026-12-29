# MIDI 2.0 profile: Leveler.WBSps.ca

Draft, under the development manufacturer identifier 7D. Written by `tools/midi2_profiles.py`; do not edit by hand.

## Profile messages (universal System Exclusive sub-ID 2)

| Sub-ID | Message |
|---|---|
| `20` | Profile Inquiry |
| `21` | Reply to Profile Inquiry |
| `22` | Set Profile On |
| `23` | Set Profile Off |
| `24` | Profile Enabled Report |
| `25` | Profile Disabled Report |

## racks (bucket CONTROL, 19)

Profile `7D 00 00 13 01`. Resources: ResourceList, DeviceInfo, State, X-Blocks.

Blocks and connections: [BLOCKS.md](../BLOCKS.md).

| Parameter | Kind |
|---|---|
| `racks/m406l/fall_s` | number |
| `racks/m406l/gate_lufs` | number |
| `racks/m406l/insert` | bool |
| `racks/m406l/max_gain_db` | number |
| `racks/m406l/on` | bool |
| `racks/m406l/out_db` | number |
| `racks/m406l/out_drive` | number |
| `racks/m406l/pre_drive` | number |
| `racks/m406l/pre_gain_db` | number |
| `racks/m406l/rise_s` | number |
| `racks/m406l/target_lufs` | number |

A further copy of a rack module is `racks/<module>-<number>/...`, with the same parameters.
