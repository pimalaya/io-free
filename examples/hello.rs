//! # Hello
//!
//! A request crate in a few lines (a request, its slot, its method on
//! [`Io`]), a coroutine asking it, and an application whose module answers
//! it. README.md shows this file as is.

use io_free::{app, io::Io, run::Run, vocab::Yields};

/// The request crate: io-net and the other domain crates are written so.
mod greet {
    use io_free::{
        driver::Yielding,
        io::Io,
        slot::Route,
        vocab::{Request, Yields},
    };

    /// Asks the host to greet a name; replies with the greeting.
    pub enum Greet {}

    impl Request for Greet {
        type Params = String;
        type Output<'a> = String;
    }

    /// The slot of the module serving it.
    pub enum GreetSlot {}

    impl Route for Greet {
        type Slot = GreetSlot;
    }

    /// The method coroutines ask it through.
    pub trait GreetAsk {
        /// Greets `name`.
        fn greet(self, name: &str) -> impl Future<Output = String>;
    }

    impl<V: Yields<Greet>> GreetAsk for Io<V> {
        fn greet(self, name: &str) -> impl Future<Output = String> {
            Yielding::<V, Greet, _>::new(name.to_owned(), |reply| reply)
        }
    }
}

/// The protocol: no host, no runtime, only requests.
async fn hello<V: Yields<greet::Greet>>(io: Io<V>) -> String {
    use greet::GreetAsk;

    io.greet("world").await
}

/// The module answering the request: a terminal here, anything elsewhere.
mod polite {
    use io_free::{
        app::{self, Serve},
        buffer::HostBuffers,
        pump::Answer,
        vocab::Yields,
    };

    use crate::greet::{Greet, GreetSlot};

    pub struct Polite;

    impl app::Module<'_> for Polite {
        type Vocab = Greet;
        type View = ();

        fn new((): ()) -> Self {
            Self
        }
    }

    impl<V: Yields<Greet>> Serve<Greet, V> for Polite {
        fn serve<B: HostBuffers>(&mut self, name: String, answer: Answer<'_, V, B>) {
            answer.reply(V::reply(format!("Hello, {name}!")));
        }
    }

    pub type Module<'a> = Polite;
    pub type Slot = GreetSlot;
}

app! {
    greet: polite;
}

fn main() {
    let mut app = App::new(&());
    println!("{}", app.run(hello));
}
