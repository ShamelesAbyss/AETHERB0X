# Frontier rollover qualification

The AFR1 session is an explicit, private copy of a Frontier world. Keep its
original portable save until the private copy is verified and durably
published. Enrollment never happens as a side effect of loading ABJF.

## Storage contract

The live owner keeps one immutable AFP1 base and up to 32 ticks or 256
accepted commands after it. The byte budget can close a segment sooner
when commands include creature cards. A new base includes all accepted
input through its exact absolute tick. Subsequent same-tick commands play
in their original order, including commands at the endpoint.

The provider must authenticate the exact base and tail together with the
private slot and publication identity. Restore only after authentication.
CRCs and generation numbers detect accidental mismatches. They provide
no authority to install a snapshot. Keep the previous authenticated save
until its replacement has been committed and read back. A failed capture
leaves the prior segment in place. The ordinary portable encoder returns
no bytes for a private session. File import remains on the ABJ decoder.

The flat representation contains AFR1, a four-byte little-endian base
length, the base bytes and the complete AFT1 tail. The maximum total is
32 MiB plus 64 KiB. A split publisher can retain the base while replacing
the small tail. The base's AFB1 binding records world identity, founding
law, absolute tick and generation. The tail repeats the identity and
generation, records elapsed ticks, and carries commands with relative
timestamps. The entire pair must belong to one authorized publication.

## Windows host measurements

Optimized Rust at eecd0da. Times are single host observations of in-memory
restoration. They exclude provider authentication, disk operations,
process startup, graphics and audio. The tests use exact byte comparison
with a trusted reference in place of a platform authenticator.

On the 64 × 64 Watershed seed 9181, four towns founded by ordinary player
commands grew through four separate child-process runs. Each process
loaded its predecessor's bytes, played 35 ticks with terrain actions,
emitted new save bytes and exited. The parent reopened each result and
compared it with uninterrupted play using canonical world bytes, civic
hash and family records. All four comparisons passed. A separate in-memory
run measured the same sequence.

| Tick | Residents | Base bytes | Tail bytes | Tail ticks | Restore ms |
|---:|---:|---:|---:|---:|---:|
| 115 | 83 | 289758 | 116 | 3 | 25.116 |
| 150 | 115 | 310168 | 116 | 6 | 33.132 |
| 185 | 173 | 333215 | 116 | 9 | 45.565 |
| 220 | 233 | 363582 | 116 | 12 | 62.494 |

Weak references confirmed that the previous base was released after
each in-memory rollover. The sizes above describe retained serialized
data. They do not measure the complete process working set.

The developed-world run began with the 9181 Living World ABJF captured
by the Android Rust game path at revision 12ce7e4. Its SHA-256 was
`cbf638dc44644eebde0b74e81f2bc1feb773406ead7406724aca54703ff6a922`.
Each cycle explicitly checkpointed the world and compared three more
ticks against uninterrupted play. All comparisons passed through 1289.

| Tick | Residents | Base bytes | Tail bytes | Restore ms |
|---:|---:|---:|---:|---:|
| 1280 | 4119 | 2263950 | 52 | 106.818 |
| 1283 | 4118 | 2263125 | 52 | 106.109 |
| 1286 | 4118 | 2262836 | 52 | 110.505 |

All four Frontier sizes reopened. Separate tests rejected corrupted
frames and mixed generations, preserved the original portable slot and
continued through 8195 commands at one tick. The original ABJ tick and
command budgets remain in force on ordinary imports.

The clock endurance run advanced a 64 × 64 Wasteland, seed 33, from
zero through tick 65541. It reached the old cutoff at 65536, crossed it,
accepted a rain command, compacted again, reopened and advanced with
exact continuation. Every 8192 ticks and again at 65537 through 65540
the test compared canonical bytes, inhabitants and civic hash before
installing the cold owner. Sampled bases used 234978 to 235170 bytes,
with 52-byte tails. The complete run took 118.82 seconds on this host.
This was an unpopulated clock test, separate from the developed world.

## Reproduction

Run these commands from the game crate. For the developed-world run,
set `AETHERBOX_DEVELOPED_ABJF` to the verified 1280-tick file above.
The process test uses pipes and clean process exits. It does not simulate
interrupted writes or Android process death.

```sh
cargo test --release --test frontier_rollover -- --nocapture --test-threads=1
cargo test --release --test frontier_rollover process_restarts -- --ignored --nocapture
cargo test --release --test frontier_rollover developed_world -- --ignored --nocapture
cargo test --release --test frontier_rollover actual_frontier_clock -- --ignored --nocapture
```
