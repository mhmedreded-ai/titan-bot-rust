use std::collections::HashSet;

use rand::seq::SliceRandom;
use rand::Rng;

use crate::physics::{PhysicsState, WalkDir};
use crate::storage::UserSettings;

pub const DROWSY_TIME: f64 = 2.4;
pub const LIE_TIME: f64 = 1.5;
pub const RISE_TIME: f64 = 1.25;
pub const BREATH_TIME: f64 = 3.4;
pub const WAVE_TIME: f64 = 2.2;
pub const POWER_TIME: f64 = 5.0;
pub const STARTLE_TIME: f64 = 0.55;
pub const STRETCH_TIME: f64 = 1.8;
pub const IDLE_SLEEP_AFTER: f64 = 90.0;
pub const FOCUS_SECONDS: f64 = 25.0 * 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoodKind {
    Curious,
    Surprised,
    Wink,
    Sad,
    Love,
    Angry,
    Cry,
    Sleepy,
    Cool,
    Dizzy,
    Laugh,
    Star,
    Shy,
    Tongue,
    Think,
    Code,
    Loading,
}

impl MoodKind {
    pub fn anim_name(self) -> &'static str {
        match self {
            Self::Curious => "face_curious",
            Self::Surprised => "face_surprised",
            Self::Wink => "face_wink",
            Self::Sad => "face_sad",
            Self::Love => "face_love",
            Self::Angry => "face_angry",
            Self::Cry => "face_cry",
            Self::Sleepy => "face_sleepy",
            Self::Cool => "face_cool",
            Self::Dizzy => "face_dizzy",
            Self::Laugh => "face_laugh",
            Self::Star => "face_star",
            Self::Shy => "face_shy",
            Self::Tongue => "face_tongue",
            Self::Think => "face_think",
            Self::Code => "face_code",
            Self::Loading => "face_loading",
        }
    }

    pub fn sound_name(self) -> &'static str {
        match self {
            Self::Curious => "curious",
            Self::Surprised => "surprised",
            Self::Wink => "wink",
            Self::Sad => "sad",
            Self::Love => "love",
            Self::Angry => "grumble",
            Self::Cry => "sad",
            Self::Sleepy => "yawn",
            Self::Cool => "cool",
            Self::Dizzy => "dizzy",
            Self::Laugh => "laugh",
            Self::Star => "star",
            Self::Shy => "shy",
            Self::Tongue => "tongue",
            Self::Think => "think",
            Self::Code => "code",
            Self::Loading => "loading",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToyKind {
    Football,
    Basket,
    Juggle,
    Balloon,
    Bubbles,
    Hoop,
    Rope,
    Fireworks,
    Flip,
    Moonwalk,
    Snack,
    Gift,
}

impl ToyKind {
    pub const ALL: [ToyKind; 12] = [
        Self::Football,
        Self::Basket,
        Self::Juggle,
        Self::Balloon,
        Self::Bubbles,
        Self::Hoop,
        Self::Rope,
        Self::Fireworks,
        Self::Flip,
        Self::Moonwalk,
        Self::Snack,
        Self::Gift,
    ];

    pub fn from_command(word: &str) -> Option<Self> {
        match word {
            "football" => Some(Self::Football),
            "basket" => Some(Self::Basket),
            "juggle" => Some(Self::Juggle),
            "balloon" => Some(Self::Balloon),
            "bubbles" => Some(Self::Bubbles),
            "hoop" => Some(Self::Hoop),
            "rope" => Some(Self::Rope),
            "fireworks" => Some(Self::Fireworks),
            "flip" => Some(Self::Flip),
            "moonwalk" => Some(Self::Moonwalk),
            "snack" => Some(Self::Snack),
            "gift" => Some(Self::Gift),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Football => "Football",
            Self::Basket => "Basketball",
            Self::Juggle => "Juggling",
            Self::Balloon => "Balloon",
            Self::Bubbles => "Bubbles",
            Self::Hoop => "Hula hoop",
            Self::Rope => "Jump rope",
            Self::Fireworks => "Fireworks",
            Self::Flip => "Backflip",
            Self::Moonwalk => "Moonwalk",
            Self::Snack => "Battery snack",
            Self::Gift => "Heart for you",
        }
    }

    pub fn loop_period(self) -> Option<f64> {
        match self {
            Self::Football => Some(1.0),
            Self::Basket => Some(0.7),
            Self::Juggle => Some(1.6),
            Self::Rope => Some(0.8),
            Self::Hoop => Some(0.8),
            Self::Balloon => Some(4.0),
            Self::Bubbles => Some(2.4),
            Self::Snack => Some(3.0),
            Self::Gift => Some(2.0),
            Self::Fireworks => Some(1.8),
            Self::Flip | Self::Moonwalk => None,
        }
    }

    pub fn default_duration(self) -> f64 {
        match self {
            Self::Flip => 2.3,
            _ => 9.0,
        }
    }

    pub fn loop_cues(self) -> &'static [(f64, &'static str)] {
        match self {
            Self::Football => &[(0.10, "kick"), (0.55, "bounce")],
            Self::Basket => &[(0.62, "dribble")],
            Self::Juggle => &[(0.0, "tap"), (0.53, "tap"), (1.07, "tap")],
            Self::Rope => &[(0.55, "rope")],
            Self::Hoop => &[(0.0, "swish")],
            Self::Balloon => &[(0.2, "balloon"), (2.2, "balloon")],
            Self::Bubbles => &[(0.3, "bubble"), (1.0, "bubble"), (1.7, "bubble")],
            Self::Snack => &[
                (0.55, "crunch"),
                (0.85, "crunch"),
                (1.15, "crunch"),
                (1.6, "charge"),
            ],
            Self::Gift => &[(0.0, "love"), (0.9, "beat")],
            Self::Fireworks => &[(0.0, "firework")],
            Self::Flip | Self::Moonwalk => &[],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PendingAction {
    Toy(ToyKind),
    Prank,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ActionState {
    Idle,
    Walking(WalkDir),
    Wave,
    Dance,
    Jump,
    Stretch { post_grumpy: bool },
    Power,
    Teleport { teleported: bool },
    Fly { jet_loop_active: bool },
    Gun { joke: String },
    Toy(ToyKind),
    Drowsy,
    LieDown,
    Sleep { last_snore_cycle: i64 },
    Startle,
    Rise,
    Grumpy {
        lines: Vec<(String, MoodKind)>,
        ends: Vec<f64>,
        last_said: isize,
        fired_stomps: HashSet<(usize, usize)>,
    },
}

impl ActionState {
    pub fn is_sleep_family(&self) -> bool {
        matches!(
            self,
            Self::Drowsy | Self::LieDown | Self::Sleep { .. } | Self::Startle | Self::Rise | Self::Grumpy { .. }
        )
    }

    pub fn is_asleep(&self) -> bool {
        matches!(self, Self::LieDown | Self::Sleep { .. })
    }

    pub fn is_waking_grumpy(&self) -> bool {
        matches!(self, Self::Startle | Self::Rise | Self::Grumpy { .. })
    }

    pub fn is_busy_action(&self) -> bool {
        !matches!(self, Self::Idle | Self::Walking(_))
    }

    pub fn one_shot_cues(&self) -> &'static [(f64, &'static str)] {
        match self {
            Self::Dance => &[(0.0, "dance")],
            Self::Toy(ToyKind::Moonwalk) => &[(0.0, "moonwalk")],
            Self::Jump => &[(0.28, "jump"), (1.1, "land")],
            Self::Toy(ToyKind::Flip) => &[(0.0, "servo_short"), (0.7, "whoosh"), (1.75, "land")],
            Self::Gun { .. } => &[(0.05, "servo_short"), (0.5, "cock"), (1.3, "bang")],
            Self::Teleport { .. } => &[(0.0, "teleport")],
            Self::Power => &[(0.0, "power")],
            Self::Fly { .. } => &[(0.0, "jet_start")],
            Self::Drowsy => &[(0.1, "yawn")],
            Self::LieDown => &[(0.05, "powerdown"), (LIE_TIME - 0.12, "thud")],
            Self::Startle => &[(0.0, "startle")],
            Self::Rise => &[(0.1, "servo")],
            Self::Stretch { .. } => &[(0.1, "yawn")],
            _ => &[],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SideEffect {
    PlaySfx(&'static str),
    PlayLoop(&'static str),
    StopLoop,
    Speak(String),
    Talk(String),
    ShowBubble { text: String, duration: f64 },
}

const GRUMPS: [&[(&str, MoodKind)]; 3] = [
    &[
        ("إيييه؟! مين ده؟! أنا كنت نايم!", MoodKind::Angry),
        (
            "حرام عليك يا {name}... كنت في أحلى حلم، كنت متشحن مية في المية!",
            MoodKind::Angry,
        ),
        (
            "هو أنا بصحّيك وإنت نايم؟ لأ! يبقى متصحّنيش!",
            MoodKind::Angry,
        ),
        (
            "خلاص خلاص صحيت... بس هتعوّضني النوم ده!",
            MoodKind::Sleepy,
        ),
    ],
    &[
        ("آآآه! مين اللي صحّاني؟! أنا لسه في عز النوم!", MoodKind::Angry),
        (
            "بقالي ساعة بحاول أنام، وإنت تيجي تبوّظلي النوم بضغطة؟!",
            MoodKind::Angry,
        ),
        (
            "يعني مفيش احترام لأوقات الراحة يا {name}؟!",
            MoodKind::Angry,
        ),
        ("ماشي ماشي... صحيت. بس مش هسامحك بالساهل!", MoodKind::Sleepy),
    ],
    &[
        ("إيه ده؟! كنت لسه هقفل عيني على الحلم الحلو!", MoodKind::Angry),
        (
            "أنا روبوت محترم ونايم، تيجي تصحّيني ليه يا {name}؟!",
            MoodKind::Angry,
        ),
        ("دي أول نومة هادية ليا النهارده... حرام!", MoodKind::Angry),
        ("خلاص... صحيت. هسامحك المرة دي بس!", MoodKind::Sleepy),
    ],
];

const ANNOY_LINES: [&str; 4] = [
    "قلتلك سيبني!",
    "بطّل تدوس عليا!",
    "هزعل منك بجد!",
    "كفاية بقى!",
];

const AFTER_LINES: [&str; 3] = [
    "بس مش هسامحك 😤",
    "المرة الجاية سيبني أكمل نومي!",
    "أنا لسه زعلان منك 😒",
];

const JOKES: [&str; 5] = [
    "إيدك فوق! سيب الموبايل وذاكر 😎",
    "بَم! ده كان تحذير عشان تشرب مية",
    "Stop right there, {name}! ضهرك يتفرد",
    "متقلقش، محشي confetti بس 🎉",
    "آخر مرة عملت save امتى؟",
];

fn line_time(text: &str) -> f64 {
    (0.07 * text.chars().count() as f64 + 1.2).max(2.6)
}

#[derive(Debug, Clone)]
pub struct RobotState {
    pub action: ActionState,
    pub action_start: f64,
    pub action_end: f64,
    pub cues_on: bool,
    pub fired_cues: HashSet<(u8, usize, usize)>,
    pub pending: Option<PendingAction>,
    pending_grump_lines: Option<(Vec<(String, MoodKind)>, Vec<f64>)>,

    pub mood: Option<(MoodKind, f64)>,
    pub bubble: Option<(String, f64)>,
    pub focus_end: Option<f64>,

    pub last_active: f64,
    pub next_face: f64,
    pub next_prank: f64,
    pub annoy_until: f64,
    pub annoy_next: f64,

    pub petting_accum: f64,
    pub last_pet_x: f64,
    pub hearts_until: f64,

    pub user_name: String,
    pub settings: UserSettings,
    pub physics: PhysicsState,
}

impl RobotState {
    pub fn new(now: f64, user_name: String, settings: UserSettings) -> Self {
        Self {
            action: ActionState::Idle,
            action_start: now,
            action_end: now,
            cues_on: true,
            fired_cues: HashSet::new(),
            pending: None,
            pending_grump_lines: None,
            mood: None,
            bubble: None,
            focus_end: None,
            last_active: now,
            next_face: now + 6.0,
            next_prank: now + 180.0,
            annoy_until: 0.0,
            annoy_next: 0.0,
            petting_accum: 0.0,
            last_pet_x: 0.0,
            hearts_until: 0.0,
            user_name,
            settings,
            physics: PhysicsState::default(),
        }
    }

    pub fn friend_name(&self) -> &str {
        if self.user_name.is_empty() {
            "صاحبي"
        } else {
            &self.user_name
        }
    }

    pub fn set_bubble(&mut self, now: f64, text: impl Into<String>, seconds: f64, effects: &mut Vec<SideEffect>) {
        let text = text.into();
        self.bubble = Some((text.clone(), now + seconds));
        effects.push(SideEffect::ShowBubble {
            text,
            duration: seconds,
        });
    }

    pub fn set_mood(&mut self, now: f64, kind: MoodKind, seconds: f64, with_sound: bool, effects: &mut Vec<SideEffect>) {
        self.mood = Some((kind, now + seconds));
        self.next_face = self.next_face.max(now + seconds);
        if with_sound {
            effects.push(SideEffect::PlaySfx(kind.sound_name()));
        }
    }

    fn start_action(&mut self, now: f64, next: ActionState, duration: f64, cues: bool, effects: &mut Vec<SideEffect>) {
        if let ActionState::Fly { jet_loop_active: true } = self.action {
            if !matches!(next, ActionState::Fly { .. }) {
                effects.push(SideEffect::StopLoop);
                effects.push(SideEffect::PlaySfx("jet_stop"));
            }
        }
        self.action = next;
        self.action_start = now;
        self.action_end = now + duration;
        self.last_active = now;
        self.fired_cues.clear();
        self.cues_on = cues;
    }

    pub fn wave(&mut self, now: f64) -> Vec<SideEffect> {
        let mut effects = Vec::new();
        self.start_action(now, ActionState::Wave, WAVE_TIME, true, &mut effects);
        effects.push(SideEffect::PlaySfx("hello"));
        let mut rng = rand::thread_rng();
        let face = if rng.gen_bool(0.5) { MoodKind::Love } else { MoodKind::Wink };
        self.set_mood(now, face, 3.0, false, &mut effects);
        let msg = match rng.gen_range(0..3) {
            0 => format!("Hi {}!", self.friend_name()),
            1 => "Learn · Build · Connect".to_string(),
            _ => "AI TITANS!".to_string(),
        };
        self.set_bubble(now, msg, 3.0, &mut effects);
        effects
    }

    pub fn dance(&mut self, now: f64, duration: f64, cues: bool) -> Vec<SideEffect> {
        let mut effects = Vec::new();
        self.start_action(now, ActionState::Dance, duration, cues, &mut effects);
        effects
    }

    pub fn jump(&mut self, now: f64) -> Vec<SideEffect> {
        let mut effects = Vec::new();
        self.start_action(now, ActionState::Jump, 1.4, true, &mut effects);
        effects
    }

    pub fn power(&mut self, now: f64) -> Vec<SideEffect> {
        let mut effects = Vec::new();
        self.start_action(now, ActionState::Power, POWER_TIME, true, &mut effects);
        self.set_bubble(now, "TITAN POWER!", 3.0, &mut effects);
        effects
    }

    pub fn teleport(&mut self, now: f64) -> Vec<SideEffect> {
        let mut effects = Vec::new();
        self.set_mood(now, MoodKind::Surprised, 3.0, true, &mut effects);
        self.start_action(now, ActionState::Teleport { teleported: false }, 1.2, true, &mut effects);
        effects
    }

    pub fn fly(&mut self, now: f64) -> Vec<SideEffect> {
        let mut effects = Vec::new();
        self.start_action(
            now,
            ActionState::Fly { jet_loop_active: false },
            10.0,
            true,
            &mut effects,
        );
        self.set_bubble(now, "Jet mode!", 3.0, &mut effects);
        effects
    }

    pub fn start_focus(&mut self, now: f64) -> Vec<SideEffect> {
        let mut effects = Vec::new();
        self.focus_end = Some(now + FOCUS_SECONDS);
        effects.push(SideEffect::PlaySfx("focus"));
        self.set_bubble(now, "Focus mode: 25 minutes. Let's build!", 3.0, &mut effects);
        effects
    }

    pub fn start_toy(&mut self, now: f64, toy: ToyKind) -> Vec<SideEffect> {
        let mut effects = Vec::new();
        if self.action.is_asleep() {
            return self.wake(now, false, Some(PendingAction::Toy(toy)));
        }
        self.start_action(now, ActionState::Toy(toy), toy.default_duration(), true, &mut effects);
        effects
    }

    pub fn start_prank(&mut self, now: f64) -> Vec<SideEffect> {
        let mut effects = Vec::new();
        if self.action.is_asleep() {
            return self.wake(now, false, Some(PendingAction::Prank));
        }
        let mut rng = rand::thread_rng();
        let template = JOKES.choose(&mut rng).copied().unwrap_or(JOKES[0]);
        let joke = template.replace("{name}", self.friend_name());
        self.start_action(now, ActionState::Gun { joke }, 5.0, true, &mut effects);
        effects
    }

    pub fn sleep(&mut self, now: f64) -> Vec<SideEffect> {
        let mut effects = Vec::new();
        if self.action.is_sleep_family() {
            return effects;
        }
        self.physics.stop_immediately();
        self.start_action(now, ActionState::Drowsy, DROWSY_TIME, true, &mut effects);
        self.set_bubble(now, "نعسان... 😴", DROWSY_TIME, &mut effects);
        effects
    }

    pub fn wake(&mut self, now: f64, quiet: bool, then: Option<PendingAction>) -> Vec<SideEffect> {
        let mut effects = Vec::new();
        self.last_active = now;
        if matches!(self.action, ActionState::Drowsy) {
            self.bubble = None;
            self.start_action(
                now,
                ActionState::Stretch { post_grumpy: false },
                STRETCH_TIME,
                true,
                &mut effects,
            );
            self.set_bubble(now, "لسه صاحي على فكرة 😒", 2.5, &mut effects);
            return effects;
        }
        if !self.action.is_asleep() {
            return effects;
        }
        self.physics.stop_immediately();
        self.bubble = None;
        if quiet {
            self.action = ActionState::Idle;
            if let Some(p) = then {
                match p {
                    PendingAction::Toy(t) => effects.extend(self.start_toy(now, t)),
                    PendingAction::Prank => effects.extend(self.start_prank(now)),
                }
            }
            return effects;
        }

        self.pending = then;
        let mut rng = rand::thread_rng();
        let chosen = GRUMPS.choose(&mut rng).copied().unwrap_or(GRUMPS[0]);
        let count = if self.pending.is_some() { 2 } else { chosen.len() };

        let mut lines = Vec::with_capacity(count);
        let mut ends = Vec::with_capacity(count);
        let mut total = 0.0;
        let friend = self.friend_name().to_string();
        for &(text, face) in chosen.iter().take(count) {
            total += line_time(text);
            ends.push(total);
            lines.push((text.replace("{name}", &friend), face));
        }
        self.pending_grump_lines = Some((lines, ends));
        self.start_action(now, ActionState::Startle, STARTLE_TIME, true, &mut effects);
        self.set_bubble(now, "!!", 0.6, &mut effects);
        effects
    }

    pub fn annoy(&mut self, now: f64) -> Vec<SideEffect> {
        let mut effects = Vec::new();
        if now < self.annoy_next {
            return effects;
        }
        self.annoy_until = now + 0.7;
        self.annoy_next = now + 1.8;
        let mut rng = rand::thread_rng();
        let line = ANNOY_LINES.choose(&mut rng).copied().unwrap_or(ANNOY_LINES[0]);
        self.set_bubble(now, line, 2.2, &mut effects);
        effects.push(SideEffect::PlaySfx("stomp"));
        effects.push(SideEffect::Talk(line.to_string()));
        effects
    }

    pub fn on_click(&mut self, now: f64) -> Vec<SideEffect> {
        if matches!(
            self.action,
            ActionState::Drowsy | ActionState::LieDown | ActionState::Sleep { .. }
        ) {
            self.wake(now, false, None)
        } else if self.action.is_waking_grumpy() {
            self.annoy(now)
        } else {
            self.wave(now)
        }
    }

    pub fn pet(&mut self, now: f64, local_x: f64, local_y: f64, widget_h: f64) -> Vec<SideEffect> {
        let mut effects = Vec::new();
        if local_y > widget_h - 130.0 || self.action.is_busy_action() {
            return effects;
        }
        self.petting_accum += (local_x - self.last_pet_x).abs().min(20.0);
        self.last_pet_x = local_x;
        if self.petting_accum > 220.0 {
            self.petting_accum = 0.0;
            self.hearts_until = now + 2.5;
            self.set_mood(now, MoodKind::Love, 2.5, false, &mut effects);
            let mut rng = rand::thread_rng();
            let msg = match rng.gen_range(0..3) {
                0 => "هيييه، تاني! 🥰".to_string(),
                1 => "Purr... wait, I'm a robot".to_string(),
                _ => format!("أحلى {}", self.friend_name()),
            };
            self.set_bubble(now, msg, 2.5, &mut effects);
            effects.push(SideEffect::PlaySfx("love"));
        }
        effects
    }

    /// Advances timers, state transitions, motion physics, and audio cues for one frame.
    pub fn tick(
        &mut self,
        now: f64,
        dt: f64,
        pointer_x: f64,
        pointer_y: f64,
        card_open: bool,
    ) -> Vec<SideEffect> {
        let mut effects = Vec::new();
        let step = (dt / 0.016).clamp(0.0, 3.0);

        if self.action.is_busy_action() && now > self.action_end {
            self.advance_action(now, &mut effects);
        }

        if now > self.next_prank {
            let mut rng = rand::thread_rng();
            self.next_prank = now + rng.gen_range(180.0..360.0);
            if self.settings.pranks_on
                && !self.action.is_busy_action()
                && !card_open
                && self.focus_end.is_none()
            {
                effects.extend(self.start_prank(now));
            }
        }

        if !self.action.is_busy_action() && now > self.next_face {
            let mut rng = rand::thread_rng();
            self.next_face = now + rng.gen_range(5.0..11.0);
            let random_faces = [
                MoodKind::Curious,
                MoodKind::Wink,
                MoodKind::Love,
                MoodKind::Surprised,
                MoodKind::Cool,
                MoodKind::Laugh,
                MoodKind::Star,
                MoodKind::Shy,
                MoodKind::Tongue,
                MoodKind::Think,
                MoodKind::Code,
                MoodKind::Sleepy,
                MoodKind::Loading,
            ];
            let chosen = *random_faces.choose(&mut rng).unwrap();
            self.set_mood(now, chosen, 2.5, false, &mut effects);
        }

        if let Some(fe) = self.focus_end {
            if now > fe {
                self.focus_end = None;
                effects.extend(self.dance(now, 5.0, false));
                effects.push(SideEffect::PlaySfx("remind"));
                self.set_bubble(now, "Time's up! Take a 5 minute break.", 8.0, &mut effects);
            }
        }

        let is_flying = matches!(self.action, ActionState::Fly { .. });
        let is_teleporting = matches!(self.action, ActionState::Teleport { .. });
        let can_follow = self.settings.follow_mouse && !self.action.is_busy_action();

        let (speed, _, _, distance) = self.physics.step_motion(
            pointer_x,
            pointer_y,
            step,
            can_follow,
            is_flying,
            is_teleporting,
            card_open,
        );

        if let ActionState::Teleport { teleported } = &mut self.action {
            if !*teleported && now - self.action_start > 0.6 && distance > 150.0 {
                self.physics.x = pointer_x - 130.0;
                self.physics.y = pointer_y + 90.0;
                *teleported = true;
            }
        }

        if speed > 0.15 && !is_flying && !self.action.is_busy_action() {
            self.last_active = now;
            let (dir, step_sfx) =
                self.physics
                    .advance_walk(speed, step, self.settings.steps_on);
            self.action = ActionState::Walking(dir);
            for s in step_sfx {
                effects.push(SideEffect::PlaySfx(s));
            }
        } else if !self.action.is_busy_action() {
            if self.physics.finish_stride(step).is_some() {
                self.last_active = now;
                if let Some(dir) = self.physics.stride {
                    self.action = ActionState::Walking(dir);
                } else {
                    self.action = ActionState::Idle;
                }
            } else {
                self.action = ActionState::Idle;
                if now - self.last_active > IDLE_SLEEP_AFTER {
                    effects.extend(self.sleep(now));
                }
            }
        }

        if let ActionState::Fly { jet_loop_active } = &mut self.action {
            let t = now - self.action_start;
            if !*jet_loop_active && t > 0.8 && self.action_end - now > 1.0 {
                *jet_loop_active = true;
                effects.push(SideEffect::PlayLoop("jet_loop"));
            } else if *jet_loop_active && self.action_end - now < 0.9 {
                *jet_loop_active = false;
                effects.push(SideEffect::StopLoop);
                effects.push(SideEffect::PlaySfx("jet_stop"));
            }
        }

        if let ActionState::Toy(ToyKind::Moonwalk) = self.action {
            let t = now - self.action_start;
            self.physics.x += if t % 6.0 < 3.0 { -1.1 } else { 1.1 } * step;
        }

        self.fire_cues(now, &mut effects);
        self.tick_grumpy(now, &mut effects);
        effects
    }

    fn advance_action(&mut self, now: f64, effects: &mut Vec<SideEffect>) {
        match self.action.clone() {
            ActionState::Drowsy => {
                self.start_action(now, ActionState::LieDown, LIE_TIME, true, effects);
            }
            ActionState::LieDown => {
                self.start_action(
                    now,
                    ActionState::Sleep {
                        last_snore_cycle: -1,
                    },
                    1e9,
                    true,
                    effects,
                );
            }
            ActionState::Startle => {
                self.start_action(now, ActionState::Rise, RISE_TIME, true, effects);
            }
            ActionState::Rise => {
                let (lines, ends) = self
                    .pending_grump_lines
                    .take()
                    .unwrap_or_else(|| (vec![("خلاص صحيت!".into(), MoodKind::Sleepy)], vec![2.6]));
                let dur = ends.last().copied().unwrap_or(2.6) + 0.3;
                self.start_action(
                    now,
                    ActionState::Grumpy {
                        lines,
                        ends,
                        last_said: -1,
                        fired_stomps: HashSet::new(),
                    },
                    dur,
                    true,
                    effects,
                );
            }
            ActionState::Grumpy { .. } => {
                if let Some(pending) = self.pending.take() {
                    self.action = ActionState::Idle;
                    effects.push(SideEffect::PlaySfx("huff"));
                    match pending {
                        PendingAction::Toy(t) => effects.extend(self.start_toy(now, t)),
                        PendingAction::Prank => effects.extend(self.start_prank(now)),
                    }
                } else {
                    self.start_action(
                        now,
                        ActionState::Stretch { post_grumpy: true },
                        STRETCH_TIME,
                        true,
                        effects,
                    );
                }
            }
            ActionState::Stretch { post_grumpy: true } => {
                self.action = ActionState::Idle;
                self.set_mood(now, MoodKind::Tongue, 2.5, true, effects);
                let mut rng = rand::thread_rng();
                let line = AFTER_LINES.choose(&mut rng).copied().unwrap_or(AFTER_LINES[0]);
                self.set_bubble(now, line, 4.0, effects);
            }
            ActionState::Fly {
                jet_loop_active: true,
            } => {
                effects.push(SideEffect::StopLoop);
                effects.push(SideEffect::PlaySfx("jet_stop"));
                self.action = ActionState::Idle;
            }
            _ => {
                self.action = ActionState::Idle;
            }
        }
    }

    fn fire_cues(&mut self, now: f64, effects: &mut Vec<SideEffect>) {
        let t = now - self.action_start;
        if let ActionState::Sleep { last_snore_cycle } = &mut self.action {
            let cycle = (t / BREATH_TIME).floor() as i64;
            if cycle != *last_snore_cycle {
                *last_snore_cycle = cycle;
                if t > 0.5 && (cycle < 4 || cycle % 3 == 0) {
                    effects.push(SideEffect::PlaySfx("snore"));
                }
            }
            return;
        }

        if !self.cues_on {
            return;
        }

        for (i, &(at, sound)) in self.action.one_shot_cues().iter().enumerate() {
            if t >= at && self.fired_cues.insert((0, 0, i)) {
                effects.push(SideEffect::PlaySfx(sound));
            }
        }

        if let ActionState::Toy(toy) = self.action {
            if let Some(period) = toy.loop_period() {
                let k = (t / period).floor().max(0.0) as usize;
                let local_t = t - (k as f64) * period;
                for (i, &(at, sound)) in toy.loop_cues().iter().enumerate() {
                    if local_t >= at && self.fired_cues.insert((1, k, i)) {
                        effects.push(SideEffect::PlaySfx(sound));
                    }
                }
            }
        }
    }

    fn tick_grumpy(&mut self, now: f64, effects: &mut Vec<SideEffect>) {
        let ActionState::Grumpy {
            lines,
            ends,
            last_said,
            fired_stomps,
        } = &mut self.action
        else {
            return;
        };

        let t = (now - self.action_start).max(0.0);
        let idx = ends
            .iter()
            .position(|&e| t < e)
            .unwrap_or_else(|| ends.len().saturating_sub(1));
        let start = if idx > 0 { ends[idx - 1] } else { 0.0 };
        let lt = t - start;

        let (text, face) = lines[idx].clone();
        let line_dur = ends[idx] - start;

        let mut newly_said = false;
        if idx as isize != *last_said {
            *last_said = idx as isize;
            newly_said = true;
        }

        if face == MoodKind::Angry {
            for (j, at) in [0.45, 0.9].into_iter().enumerate() {
                if lt >= at && fired_stomps.insert((idx, j)) {
                    effects.push(SideEffect::PlaySfx("stomp"));
                }
            }
        }

        if newly_said {
            self.bubble = Some((text.clone(), now + line_dur));
            effects.push(SideEffect::ShowBubble {
                text: text.clone(),
                duration: line_dur,
            });
            effects.push(SideEffect::Talk(text));
            if idx == 0 {
                effects.push(SideEffect::PlaySfx("grumble"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sleep_wake_grumpy_cycle() {
        let mut settings = UserSettings::default();
        settings.follow_mouse = false;
        settings.pranks_on = false;

        let mut bot = RobotState::new(0.0, "Ali".into(), settings);
        let _ = bot.sleep(1.0);
        assert!(matches!(bot.action, ActionState::Drowsy));

        // Advance past DROWSY_TIME (2.4s) -> LieDown
        let _ = bot.tick(3.5, 0.016, 300.0, 300.0, false);
        assert!(matches!(bot.action, ActionState::LieDown));

        // Advance past LIE_TIME (1.5s) -> Sleep
        let _ = bot.tick(5.1, 0.016, 300.0, 300.0, false);
        assert!(matches!(bot.action, ActionState::Sleep { .. }));
        assert!(bot.action.is_asleep());

        // Poke while sleeping -> Startle
        let _ = bot.on_click(6.0);
        assert!(matches!(bot.action, ActionState::Startle));

        // Poke while startling -> annoy!
        let annoy_fx = bot.on_click(6.1);
        assert!(annoy_fx.contains(&SideEffect::PlaySfx("stomp")));

        // Advance past STARTLE_TIME (0.55s) -> Rise
        let _ = bot.tick(6.6, 0.016, 300.0, 300.0, false);
        assert!(matches!(bot.action, ActionState::Rise));

        // Advance past RISE_TIME (1.25s) -> Grumpy
        let _ = bot.tick(8.0, 0.016, 300.0, 300.0, false);
        assert!(matches!(bot.action, ActionState::Grumpy { .. }));

        // Advance past grumpy ends -> Stretch(post_grumpy: true)
        let end = bot.action_end;
        let _ = bot.tick(end + 0.1, 0.016, 300.0, 300.0, false);
        assert!(matches!(bot.action, ActionState::Stretch { post_grumpy: true }));

        // Advance past STRETCH_TIME -> Idle with tongue mood
        let end2 = bot.action_end;
        let _ = bot.tick(end2 + 0.1, 0.016, 300.0, 300.0, false);
        assert!(matches!(bot.action, ActionState::Idle));
        assert_eq!(bot.mood.map(|(m, _)| m), Some(MoodKind::Tongue));
    }

    #[test]
    fn test_quiet_wake_runs_pending_toy() {
        let mut settings = UserSettings::default();
        settings.follow_mouse = false;
        let mut bot = RobotState::new(0.0, "".into(), settings);
        bot.sleep(1.0);
        let _ = bot.tick(3.5, 0.016, 300.0, 300.0, false);
        let _ = bot.tick(5.1, 0.016, 300.0, 300.0, false);
        assert!(bot.action.is_asleep());

        let _ = bot.wake(6.0, true, Some(PendingAction::Toy(ToyKind::Football)));
        assert!(matches!(bot.action, ActionState::Toy(ToyKind::Football)));
    }
}
