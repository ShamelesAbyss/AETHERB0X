# Seven towns show a Dawn. Three carry Krag’s.

**A read-only Watershed experiment** · Seed 9181 · Tick 680

Imagine a map that lights up every town where someone can show you the Dawn stitch. Seven lights appear in the valley that kept expanding. Now ask who learned that pattern through Krag Irondelve’s household. Four lights go out.

Try tracing one of the missing lights. Fald Quarryman #27 left Cairnhaven for Cairnvale. Fald’s own stitch happens to be a Dawn. The register records no guardian for Fald, so there is no link to Krag’s household. A surname can be just as misleading. Ulf Slate #23 came from the same town where Erik Slate #14 lived, then founded Cairnhold. No adoption connects them.

## A birth one tick after a founding

Both histories begin with the same [First Light opening](kinship.md#replaying-three-generations). In one valley expansion paused between ticks 120 and 640. In the other, expansion continued.

| At tick 680 | Expansion paused | Expansion continued |
| --- | --- | --- |
| Erik Slate #14 founded Cairnreach | Tick 679 | Tick 135 |
| Thorn Slate #22 entered the register | Tick 680 | Tick 136 |
| Thorn’s adoptive guardian | Krag Slate #18 | Krag Irondelve #6 |
| Thorn’s generation | Third | Second |
| Towns with any household’s Dawn | 3 | 7 |
| Towns with Krag Irondelve’s Dawn | 2 | 3 |
| Towns where a child learned Krag’s Dawn | Cairnford | Cairnford |

Thorn has the same name and worker number in both histories. Compare the guardians. At tick 136, Krag Slate had lived just 40 ticks. At tick 680, Krag Slate had lived 584 ticks, past the 512 required for someone born in the valley to adopt. Worker numbers identify residents within a history. They cannot establish that a life unfolded the same way after the histories split.

In both valleys the founding preceded the birth by exactly one tick. That timing alone cannot establish a cause. The extra town carrying Krag’s Dawn in the continuously expanding valley is Cairnhaven, where Grun Slate #16 lives. Even there, the register shows no local adoption into that line. Bringing a pattern somewhere and passing it on there are different milestones.

## What a town can lose

Hilda Irondelve #5’s Fir followed Boric Slate #12 to Cairnwatch at tick 103. When Boric died at tick 224, Cairnwatch lost its only carrier of that line. The Fir survives in Cairnhollow with Hilda and three adopted children. Both histories preserve that difference between a branch ending locally and an entire household dying out.

## How the experiment works

The experiment treats a recorded adoption as passing down the household’s oldest loom stitch. This is a way to read the family record. The simulation records births, moves and losses, and makes no claim to have observed a lesson. A resident without a recorded guardian starts a separate line. Neither the motif, the name nor the address can merge lines.

`World::carried_customs()` returns a snapshot keyed by worker number. The oldest known guardian identifies a line. Each town lists its living carriers, its total adoptions into the line and how many of those adoptees live there now. The last recorded departure or loss helps explain an empty town. A newer departure can follow an earlier loss. Always check the living list before concluding that a line has disappeared.

The query walks the register once in worker order, then reads the retained events. It looks up the guardian’s line and generation directly, even for a very long family tree. If the event window has rolled over, `omitted_events` warns that an intermediate stop or a departure may be missing. Original homes, guardian links and living carriers still come from the full register. Unsupported worlds return no snapshot.

## Reproduce the comparison

From `apps/aetherbox`, choose a fresh directory on your build volume for the pair. If you already made the backups, skip the first command. The report reads them without writing to either file.

```sh
cargo run --release --locked --offline -j 2 --example three_generations -- "$PAIR"
cargo run --release --locked --offline -j 2 --example carried_customs -- "$PAIR"
cargo test --release --locked --offline -j 2 --lib -- carried_customs kinship
```

The report checks the original journal bytes, compares canonical world state before and after the query, and repeats the query on a fresh replay. The focused tests cover identical names and motifs, sea travel, local teaching, loss, truncated events and a synthetic line of 98,340 people. The experiment has no player controls, new save fields or effect on resident decisions.
