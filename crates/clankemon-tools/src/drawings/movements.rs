//! What a clankemon can do, as the AI model is told.

use anyhow::{Context as _, Result};

#[derive(Debug)]
pub struct Movement {
    pub name: &'static str,
    /// Whether it goes on until something else happens. The others play once.
    pub loops: bool,
    pub brief: &'static str,
}

impl Movement {
    /// A baby doesn't work yet.
    pub fn is_for(&self, form: &str) -> bool {
        form != "baby" || self.name != "working"
    }
}

pub fn movement(name: &str) -> Result<&'static Movement> {
    MOVEMENTS.iter().find(|it| it.name == name).with_context(|| format!("there's no movement {name}"))
}

pub const MOVEMENTS: &[Movement] = &[
    Movement {
        name: "idle",
        loops: true,
        brief: "a loop of 7 to 9 seconds. Nothing special is going on. It breathes, blinks two or three times \
                at irregular moments (each blink is over within 0.2 seconds, and its eyes are open the rest of \
                the time), and one part of it moves a little.",
    },
    Movement {
        name: "working",
        loops: true,
        brief: "a loop of 3 to 5 seconds. Its human's AI agent is working, and it's busy with something of its \
                own. You have to see at once that it's busy, and not only standing there.",
    },
    Movement {
        name: "needs-you",
        loops: true,
        brief: "a loop of 4 to 6 seconds. The agent has a question, and the creature HOLDS A POSE until its \
                human answers: one arm, paw, wing, fin or whatever it can lift is up high and stays up the \
                whole time, like a child in school who knows the answer. The hand or tip at its end waves a \
                little, two or three times, then it only holds. It looks at the human with a normal, friendly \
                face and a closed mouth. It does not jump, does not crouch, does not dance, and never lowers \
                the arm.",
    },
    Movement {
        name: "stuck",
        loops: true,
        brief: "a loop of 4 to 6 seconds. The AI agent of its human has run out of usage or has crashed, and \
                nothing goes on. The creature HAS FALLEN OVER and stays there like a knocked-out character in \
                a silly cartoon. It is funny and harmless: not sad, and nothing hurts. It lies flat, like a \
                dropped puppet. Its limbs are flung out and limp, and now and then a leg kicks, a tail flops \
                or an ear drops.",
    },
    Movement {
        name: "talking",
        loops: true,
        brief: "a loop of 3 to 4 seconds. It says a sentence to its human, and is really into it. The mouth \
                (\"mouth-open\") opens and closes seven to ten times, at irregular moments, each time for 0.1 to \
                0.25 seconds. The head nods at the important words and tilts once, the body goes along a \
                little, and one limb, wing, ear or tail makes a gesture that fits what it says. The eyes are \
                open, with one blink.",
    },
    Movement {
        name: "celebrating",
        loops: false,
        brief: "once, 2.4 seconds. A task is done, and it is happy. It crouches, jumps up with everything that \
                it can throw into the air, laughs, comes right back down, lands with its weight and settles. \
                It is one quick burst of joy, and nothing stays up. The mouth is open in a big laugh from the \
                jump until it has landed, and at the highest point the eyes may be closed from laughing.",
    },
    Movement {
        name: "sleeping",
        loops: true,
        brief: "a loop of 5 to 6 seconds. It sleeps the whole time in its sleeping pose, and you can see from \
                the other side of the room that it is alive. It breathes deeply: the body swells and sinks \
                clearly, and the head and whatever lies on the body go up and down with it, a little later. On \
                top of that, three or four other parts move in their own time: an ear or fin flicks, the tip \
                of the tail curls and uncurls, a paw twitches in a dream, the head sinks a bit deeper and \
                comes back. Calm and cute, but never still.",
    },
];
