# TLE Parser

A Rust library that reads satellite Two-Line Element sets (CelesTrak format) into typed values, returning a typed error for bad input instead of panicking.

## Language

**TLE (Two-Line Element set)**: A fixed-width text record of a satellite's orbit at one moment (the epoch), as two 69-character lines, optionally preceded by a name line.
_Avoid_: ephemeris, orbit file

**Line 1 / Line 2**: The two data lines of a TLE, each starting with its line number. Line 1 holds identity, epoch and drag terms; Line 2 holds the orbital elements.
_Avoid_: first row, second row

**Name line (Line 0)**: The optional satellite name above Line 1.
_Avoid_: header, title

**Field**: One value in a line, found by its fixed column range, never by splitting on spaces.
_Avoid_: token, column

**Column range**: The 1-based, inclusive character positions a field occupies in the CelesTrak format.
_Avoid_: offset

**Checksum**: The last digit (column 69) of each data line: the sum of its digits, with each `-` counting as 1, modulo 10.
_Avoid_: hash, CRC
