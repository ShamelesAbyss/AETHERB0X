# Trade Winds · The eight ticks that changed Ashreach

At tick 127, Cairnwatch has an ally, a dry road and goods to send. Its caravan still cannot leave. Nobody eligible is at the hearth.

One tick later Cairnwatch finishes a house and adds Dagna Flint #37 to the register. Send a caravan now and the town chooses Dagna. Eight ticks later, Willowhollow receives the timber. For the first time the three towns have each traded or shared supplies directly with both partners.

## Play the decision

Run the example from `apps/aetherbox`. Omit the directory argument to print the story without creating files. To get the three ordinary world backups, supply a fresh directory on your build volume.

```sh
cargo run --release --locked --offline -j 2 --example trade_winds -- "$NEW_DIRECTORY"
```

Use **World → Import world backup as new slot**, then **Load saved world**. Import one at a time because all three share a seed. Start with `decision-128.abj` and keep it paused. Choose **Towns → Land caravan**, tap Cairnwatch at (20, 24), then Willowhollow at (20, 32). Press **Play** and watch for the return journey. To compare the same sixteen ticks without that order, open `wait-144.abj`. The other ending is `send-144.abj`.

| Tick | What the towns actually received |
| ---: | --- |
| 48 | Willowhollow’s ship delivered 12 food to Ashreach. |
| 79 | A caravan from Ashreach delivered two timber to Cairnwatch. |
| 94 | The same caravan brought two stone home to Ashreach. |
| 136 | If dispatched, Dagna delivered two timber to Willowhollow. |
| 144 | Dagna returned to Cairnwatch with two stone. |

Before Dagna’s delivery, losing either exchange with Ashreach would split the three-town network. In the waiting branch Ashreach still connects the other two towns at tick 144. In the sending branch, every pair has another chain of contacts. The dispatch alone changed nothing on the contact map. The change came when the timber arrived.

Now look at only the last 96 ticks of that sending branch. The window starts at tick 49, one tick after the ship unloaded. Cairnwatch becomes the only shared contact. The road and the sea stayed where they were. The evidence you chose to count changed.

## What the map measures

The example begins with Three Hearths on seed 7433. Nine ordinary raises grade the approaches to the three towns. Three alliances, a supply order at tick 41 and a caravan order at tick 64 set up the decision. Gathering, construction, crew selection and travel all run through the existing simulation. Both endings share the same history up to the decision at tick 128.

`world.trade_winds(first_tick)` reads retained records from that tick onward. It counts local timber-for-stone swaps, timber deliveries and successful stone returns by caravan, allied food aid and food unloaded by ship. Each receipt keeps its direction. One delivery establishes contact. Repeated deliveries between the same pair share one link.

The result includes isolated populated towns, links whose loss would split a group, the shortest other chain for each remaining link, and towns whose removal would separate their neighbors. Former deliveries involving an empty settlement stay in a separate list. Each source reports its oldest retained tick and record count. Older contacts may have fallen outside those bounded logs.

A chain shows who exchanged goods with whom. It cannot establish that cargo passed through a third town or that any route remains passable today. This experimental map is available to Rust callers and the example. The player can use the existing map controls to play both endings.
