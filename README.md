# NEX

To run the kernel and auto-compiling programs from [nex.toml](./nex.toml), run `cargo run -- run --auto-run`.
This is the simplest way to get started.
To add a program to the filesystem image and have it accessible when starting the kernel, 
add it to the `nex.toml` file under the `[PROGRAMS]` section. This will add it to the filesystem image
on the next build when running `cargo run -- run`.

For more info see the [docs](./docs) folder.