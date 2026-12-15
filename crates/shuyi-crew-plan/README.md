# shuyi-crew-plan

The planner of [Shuyi Crew](https://crates.io/crates/shuyi-crew): from
the work items, their footprints and the runs in flight, which items may
start together, and in what order.

It only decides. It is pure: `no_std` (with `alloc`), no I/O, no clock,
no floats, and the same plan byte for byte from the same inputs. Its
only dependency is `serde`, without `std`. The `shuyi-crew` program
reads the files and runs the commands, then asks this crate.

- `plan` takes the graph of open items, the running items and the
  parameters (the cap, the holds, the weights, the project's conflict
  verdicts), and returns the items to run, the speculative ones, and
  every other open item with one reason.
- `pair` is the conflict score of two items.
- `check` reports what is wrong with a graph: cycles, unknown ids,
  dangling resources.
- `land_steps` is the list of steps a landing takes for an item.

The crate docs say more, and the repository has the rest:
<https://github.com/ibasho-corp/shuyi-crew>.

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at
your option. "Shuyi" is a person's name, and the name Shuyi Crew is not
covered by those licenses: please give a fork its own name.
