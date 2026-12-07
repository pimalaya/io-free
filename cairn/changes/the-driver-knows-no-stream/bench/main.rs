use std::{env, hint::black_box, pin::pin};

use io_free::{
    buffer::ReadBuffer,
    io::Io,
    net::{Handle, NetOutput, NetYield},
    pump::{Pump, PumpState},
    vocab,
};

vocab! {
    App, AppYield, AppOutput {
        Net(group io_free::net_group),
    }
}

const H: Handle = Handle(0);

fn drive<F: Future>(coroutine: F, reply: &[u8]) -> F::Output {
    let coroutine = pin!(coroutine);
    let mut buffer = ReadBuffer::new(4096, 65536);
    let mut pump = Pump::<App, _, _>::new(coroutine, &mut buffer);

    loop {
        match pump.resume() {
            PumpState::Yielded { request, mut answer } => match request {
                AppYield::Net(NetYield::Read((handle, _))) => {
                    let spare = answer.spare(handle).unwrap();
                    spare[..reply.len()].copy_from_slice(reply);
                    answer.filled(handle, reply.len());
                }
                AppYield::Net(NetYield::Write((_, bytes))) => {
                    black_box(bytes);
                    answer.reply(AppOutput::Net(NetOutput::Write(Ok(()))));
                }
                _ => unreachable!(),
            },
            PumpState::Complete(output) => break output,
        }
    }
}

fn smtp_drive<F: Future>(coroutine: F) -> F::Output {
    use io_smtp::coroutine::{Smtp, SmtpOutput, SmtpYield};

    let coroutine = pin!(coroutine);
    let mut buffer = ReadBuffer::new(4096, 65536);
    let mut pump = Pump::<Smtp, _, _>::new(coroutine, &mut buffer);
    let reply = b"250 OK\r\n";

    loop {
        match pump.resume() {
            PumpState::Yielded { request, mut answer } => match request {
                SmtpYield::Net(NetYield::Read((handle, _))) => {
                    let spare = answer.spare(handle).unwrap();
                    spare[..reply.len()].copy_from_slice(reply);
                    answer.filled(handle, reply.len());
                }
                SmtpYield::Net(NetYield::Write((_, bytes))) => {
                    black_box(bytes);
                    answer.reply(SmtpOutput::Net(NetOutput::Write(Ok(()))));
                }
                _ => unreachable!(),
            },
            PumpState::Complete(output) => break output,
        }
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let mode = args.next().unwrap();
    let n: usize = args.next().unwrap().parse().unwrap();
    let n = black_box(n);
    let io = Io::<App>::new();

    let sum = match mode.as_str() {
        "peek" => drive(
            async move {
                let mut sum = 0;
                for _ in 0..n {
                    sum += io.peek(H, |view| black_box(view.data().len())).await;
                }
                sum
            },
            b"x",
        ),
        "read" => drive(
            async move {
                let mut sum = 0;
                for _ in 0..n {
                    sum += io
                        .read(H, |mut view| {
                            let len = view.data().len();
                            view.consume(len);
                            len
                        })
                        .await
                        .unwrap();
                }
                sum
            },
            b"x",
        ),
        "until" => drive(
            async move {
                let mut sum = 0;
                for _ in 0..n {
                    sum += io
                        .read_until(H, |mut view| match view.data().first() {
                            Some(_) => {
                                view.consume(1);
                                Some(1)
                            }
                            None => None,
                        })
                        .await
                        .unwrap();
                }
                sum
            },
            b"x",
        ),
        "write" => drive(
            async move {
                for _ in 0..n {
                    io.write(H, &[b"NOOP\r\n"]).await.unwrap();
                }
                n
            },
            b"x",
        ),
        "noop" => smtp_drive(async move {
            let io = Io::<io_smtp::coroutine::Smtp>::new();
            for _ in 0..n {
                io_smtp::rfc5321::noop::smtp_noop(io, H).await.unwrap();
            }
            n
        }),
        _ => panic!("unknown mode"),
    };

    black_box(sum);
}

