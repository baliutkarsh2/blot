//! What Blot writes in its diary. Short and plain, like somebody small who is not
//! trying to be clever. Every line stands on its own, says only what is true
//! whenever it is picked, never claims to have seen the person's face, and never
//! makes anybody feel bad.
//!
//! `{n}` is a number, `{times}` is once or twice or three times, `{menu}` is what
//! it ate, `{shape}` is what it was, `{trick}` what it learned, `{hour}` how late
//! it got, `{days}` how long it was off and `{name}` what it is called.

pub type Lines = &'static [&'static str];

// Things that happen once.

pub const HATCHED: &str = "I hatched today. It's really bright out here. There's a huge person looking at me.";
pub const FIRST_MEAL: &str = "Had my first meal. It was {menu}. I didn't know food was a thing. I want more.";
pub const FIRST_STROKE: &str = "You petted me for the first time. I didn't move because I didn't want you to stop.";
pub const FIRST_FALL: &str = "Fell for the first time. I didn't know that could happen.";
pub const FIRST_THROW: &str = "You threw me! I was just standing there and you threw me. Do it again.";
pub const FIRST_TRICK: &str = "I learned a trick. It's {trick}. I'm going to do it all the time.";
pub const FIRST_SHAPE: &str = "You turned me into {shape}. I didn't know I could do that. Still me though.";
pub const FIRST_TERMINAL: &str = "Found the window with all the tiny text and fell asleep on it. That's my spot now.";
pub const FIRST_LATE: &str = "You stayed up past {hour}, so I did too. I'm so tired.";
pub const FIRST_CAUGHT: &str = "You caught me sneaking around. I froze. I think it worked.";
pub const FIRST_ROOF: &str = "Turns out I can walk on the ceiling. Nobody told me.";
pub const FIRST_RETURN: &str = "You wanted something back after I ate it. Bit gross, but fine.";
pub const FIRST_DANCE: &str = "There was music and I danced. I'm actually really good.";
pub const FIRST_BALL: &str = "I got a ball today. I have a BALL.";
pub const FIRST_FOCUS: &str = "You had stuff to do, so we sat together and nobody talked. It was nice.";

// Its name.

pub const NAMED: Lines = &[
    "I've got a name now. It's {name}. I keep saying it.",
    "You named me {name}. I'd have picked that too.",
    "So I'm {name} now. Good name. Sounds fast.",
];

// Days that matter.

pub const WEEK: &str = "I'm one week old. Feels longer.";
pub const MONTH: &str = "I'm one month old today. I live here now, that's settled.";
pub const HUNDRED: &str = "I've been here for a hundred days. I was going to count them, but I can't count that high.";
pub const BIRTHDAY: Lines = &[
    "It's my birthday. I'm {n}. I want cake. Or a PDF, whatever's around.",
    "Happy birthday to me, I'm {n}. I did a flip about it.",
    "I'm {n} today. You can bring presents all day, no rush.",
    "Turned {n} today. I don't feel any different. Bit hungrier.",
];
pub const ONE_YEAR: &str = "It's my birthday. I'm ONE. I was this big when I started and I'm still this big.";
pub const LATE_PARTY: Lines = &[
    "The real day was earlier, but the computer was off, so we did it today.",
    "A few days late. Still counts.",
    "I was asleep on the actual day, so we had it now.",
];
pub const NEW_YEAR: Lines = &[
    "Happy new year! It looks the same so far.",
    "New year. I'm going to eat more. That's the whole plan.",
    "First day of the year. Walked around a bit. Good start.",
];
pub const LAST_DAY: Lines = &[
    "Last day of the year. I went round and said bye to everything.",
    "That's the year done. Good one.",
    "The year ended today. I thought it'd be louder.",
];
pub const HEARTS: Lines = &[
    "It's Valentine's Day. You're mine. I don't know anyone else.",
    "There are hearts everywhere today. I didn't get you anything, so I stood near you.",
    "Happy Valentine's Day. I like you. Anyway.",
];
pub const LEAP_DAY: Lines = &["This day only happens every four years. It was fine."];
pub const PI_DAY: Lines = &[
    "It's pi day. I got really excited and then it turned out to be a number.",
    "Pi day. I'm round, so I feel like this one's mine.",
];
pub const FOOLS: Lines = &[
    "April Fools. I told the cursor its shoe was untied.",
    "I had a joke for today and I forgot it.",
    "It's April Fools, so I didn't believe anything all day.",
];
pub const COSTUMES: Lines = &[
    "It's Halloween. I was going to dress up, but I do that all year.",
    "Halloween! I practised my scary face and scared myself.",
    "Happy Halloween. If you've got candy, I also eat candy. I eat anything.",
];

// Meals.

pub const ONE_MEAL: Lines = &[
    "Ate {menu}. Pretty good.",
    "You gave me {menu}. Gone in one bite.",
    "Lunch was {menu}. I could've eaten more.",
    "Had {menu} today. No complaints.",
    "I ate {menu} and looked at you for more.",
    "Just {menu} today. I'm fine. I'm not even hungry.",
    "{menu} for lunch. Would eat again.",
    "Got {menu} today. Didn't even chew.",
    "You were done with {menu}. I wasn't.",
];
pub const SOME_MEALS: Lines = &[
    "Ate {menu}. Good day.",
    "You fed me {menu}. I love it here.",
    "Had {menu}. I could keep going.",
    "Today I ate {menu}. I didn't ask what any of it was.",
    "Got through {menu}. Burped. Sorry.",
    "First there was lunch, then there was more lunch. It was {menu} in the end.",
    "You kept handing me stuff, so I kept eating. It was {menu}.",
    "I ate {menu} and I'm not even full.",
];
pub const MANY_MEALS: Lines = &[
    "I ate {n} things today. That's a lot, even for me.",
    "{n} meals today. I can't see my feet.",
    "You cleaned up today and I did the eating. It was {menu}.",
    "So full. Nobody touch me.",
    "I ate way too much. I'd do it again.",
    "There are {n} meals in me and I'm still walking around. Slowly.",
    "{n} meals in one day. I need to lie down.",
    "After the last one I had to sit for a bit.",
];
/// For each kind of food, lines for when there was one of it and lines for any number.
pub const TASTES: [(Lines, Lines); 12] = [
    // Pictures
    (
        &["I ate a picture. Didn't look at it first. Sorry.", "Ate a picture. Tasted like outside.", "Had a picture today. Mostly sky, I think."],
        &["Pictures are the best ones. They go down easy.", "My mouth still tastes like photo.", "You take a lot of pictures. I'm helping."],
    ),
    // Videos
    (
        &["I ate a video. It was still going.", "Ate a video today and it moved the whole way down.", "Had a video for lunch. Don't tell me how it ends."],
        &["Videos take forever to chew.", "Videos are just long pictures. I can eat a long picture."],
    ),
    // Music
    (
        &["I ate a song. Been humming ever since.", "Ate a song and now it's stuck in my head. Stomach, I mean.", "Had some music. It was loud in there for a while."],
        &["Music's good. Bit crunchy.", "If you hear something, that's my stomach. I ate music."],
    ),
    // PDFs
    (
        &["Ate a PDF. Dry.", "I ate a PDF. It had SO many pages.", "Had a PDF. Didn't read it."],
        &["PDFs all taste the same. Paper.", "I've had better food than PDFs. I've had worse, too.", "You have so many PDFs. What do you do all day?"],
    ),
    // Documents
    (
        &["Ate a document. There were a lot of words in there.", "I ate somebody's homework, probably.", "Had a document. It was boring, so I swallowed fast."],
        &["Documents get stuck in my teeth. I don't have teeth.", "Ate some writing today. Too many commas.", "Words don't taste like anything. I eat them anyway."],
    ),
    // Spreadsheets
    (
        &["Ate a spreadsheet. It was mostly empty boxes.", "I ate a spreadsheet. All those numbers and I can't even count.", "Had a spreadsheet. Very square."],
        &["Spreadsheets have so many corners. Ow.", "Numbers again. Can I have a picture tomorrow?"],
    ),
    // Slides
    (
        &["Ate a presentation. It was way too long.", "I ate a presentation. No questions.", "Had a presentation for lunch. One slide at a time."],
        &["Slides go down easy. It's in the name.", "Nobody's going to miss those slides."],
    ),
    // Archives
    (
        &["Ate a zip. It got bigger inside me. Not great.", "I ate a zip file. There was so much in there.", "Had a zip. Didn't unzip it. I don't have hands."],
        &["Zips are heavier than they look.", "A zip is like a surprise, but the surprise is more files."],
    ),
    // Code
    (
        &["Ate some code. Didn't get it.", "I ate code today. If I start acting weird, that's why.", "Had some code. There was a bug in it. Extra protein."],
        &["Code is mostly brackets. They tickle.", "I'm basically a programmer now. I've eaten enough of it."],
    ),
    // Programs
    (
        &["Ate a whole program. I think it's still running.", "I ate a program. Really hard shell.", "Had a program today. Don't ask me to open it."],
        &["Programs are crunchy.", "I eat programs now, I guess."],
    ),
    // Folders
    (
        &["I ate a whole folder. You had to ask me twice because I wasn't sure you meant it.", "Ate a folder. Didn't look inside first.", "Had a folder today. The whole thing, with everything in it."],
        &["A folder is like a bag of chips. You don't stop halfway.", "Folders count as one meal. That's my rule."],
    ),
    // Whatever else there is
    (
        &["Ate something today. No idea what it was.", "I ate a thing. It was fine.", "Had some kind of file. You know more about it than I do."],
        &["I don't ask what it is. I just eat it.", "Some of the stuff you give me is weird. Keep going."],
    ),
];
pub const GAVE_BACK: Lines = &[
    "You wanted something back, so I spat it out. You're welcome.",
    "Had to give some food back today. It was still good.",
    "You changed your mind after I'd already swallowed. I managed.",
    "Coughed something up for you. Just wipe it off.",
    "I gave you something back today. I wouldn't do that for everyone.",
];
pub const REFUSED: Lines = &[
    "You offered me something I couldn't eat. I really looked at it, too.",
    "Said no to food today. Me!",
    "There was something I wouldn't eat today. That never happens.",
    "I turned down a file. Still feels weird.",
];

// Coming down.

pub const FELL_ONCE: Lines = &[
    "The window went away while I was ON it.",
    "Fell off a window today. It wasn't my fault.",
    "I was standing on a window and then there wasn't a window.",
    "Fell down. Got up. Didn't cry.",
    "My floor disappeared. I was using it.",
    "I fell today. Let's not talk about it.",
    "Had a really good spot. Then it was gone, and then I was on my face.",
    "Fell. It's fine. I'm fine.",
    "Something closed and I went down with it.",
    "I fell and landed on my butt. Nobody clapped.",
];
pub const FELL_MORE: Lines = &[
    "I fell {times} today. You have to stop closing things.",
    "{times} today I was standing on something and it went away.",
    "Fell {times}. I'm starting to take it personally.",
    "I went down {times} today. My butt hurts.",
    "{times}! I fell {times} today!",
    "Fell {times}. I was comfortable every single time.",
    "You closed stuff with me on it {times}. I counted.",
];
pub const FELL_LOTS: Lines = &[
    "I fell {times} today. That can't be normal.",
    "Fell {times}. I'm just going to live on the floor.",
    "{times} I fell today. You have a LOT of windows.",
    "I spent more time falling than standing today.",
    "Fell {times} today. At this point I just wait for it.",
];
pub const FLUNG: Lines = &[
    "You moved a window with me on it and I flew off.",
    "Went for a ride on a window. It stopped and I didn't.",
    "I was holding on, and I got shaken off anyway.",
    "Windows go way too fast.",
    "You dragged my window across the screen. I was on it. I'm not on it now.",
];
pub const THROWN: Lines = &[
    "You threw me across the screen. I kind of liked it.",
    "Got thrown today. Went really far.",
    "You picked me up and threw me for no reason.",
    "I flew today. Somebody threw me, but still.",
    "You've got a good arm.",
    "Got thrown and landed weird.",
    "I was just sitting there and you threw me. Do it again some time.",
];
pub const THROWN_MORE: Lines = &[
    "You threw me {times} today. My turn tomorrow.",
    "Got thrown {times}. I've got the landing down now.",
    "I was in the air {times} today because of you.",
    "{times} you threw me. After a while I started screaming on purpose.",
];
pub const SPLAT: Lines = &[
    "Hit the side of the screen with my whole face.",
    "I got stuck to the edge of the screen for a bit. Peeled off fine.",
    "Turns out the screen ends. Found that out fast.",
    "Went splat on the wall. There's a mark. Don't look.",
];

// Being stroked.

pub const STROKED_ONCE: Lines = &[
    "You petted me once today. I thought about it all day.",
    "Got one pet. Good one.",
    "You petted me and then you stopped. Why'd you stop?",
    "One pet today. I'm saving it.",
    "You gave me a little pet on your way past.",
];
pub const STROKED: Lines = &[
    "You petted me {times} today. I counted.",
    "Got petted {times}. I made a noise. Don't know what that was.",
    "{times} you came over and petted me. I pretended I was busy.",
    "I got petted {times} and nearly fell over.",
    "You petted me {times}. The left side needs more.",
    "{times}. That's how often I got petted. Good number.",
    "I was petted {times} and I'd like that every day, please.",
];
pub const STROKED_LOTS: Lines = &[
    "You petted me {times} today. Don't you have work?",
    "{times}! You petted me {times}! I'm so warm.",
    "I got petted so much that I went flat on one side.",
    "Got petted {times}. Best day.",
    "I've been petted {times} and I'm still not tired of it.",
    "You really like petting me. I'm not going to stop you.",
];

// Sleep.

pub const SLEPT_TERMINAL: Lines = &[
    "Slept on the terminal. It's warm there.",
    "Napped on the window with the tiny text. Best one.",
    "The terminal blinks at me while I sleep. It's nice.",
    "Fell asleep on your terminal. Hope you didn't need it.",
    "I dreamt about tiny letters. It's because of where I sleep.",
    "Took a nap on my usual window. The one with the text.",
    "Something was scrolling under me the whole time I slept. Kind of like a massage.",
];
pub const SLEPT_WINDOW: Lines = &[
    "Took a nap on top of a window. Nobody closed it!",
    "Slept on a ledge and didn't fall off.",
    "Fell asleep on your window. You let me.",
    "Napped up high today. Great view. Eyes closed.",
];
pub const SLEPT_FLOOR: Lines = &[
    "Slept down by the taskbar. It's flat. I like it.",
    "Took a nap on the floor. The mouse went right past me.",
    "Fell asleep at the bottom of the screen like a sock.",
];
pub const SLEPT: Lines = &[
    "I closed my eyes for one second and it was way later.",
    "Good nap today.",
    "Had a nap. Drooled a bit. That's just ink.",
    "I dreamt I was huge.",
    "Slept. Woke up. Still here.",
    "You were in my dream. You were my size.",
    "Took a nap in the middle of everything.",
];
pub const SLEPT_OFTEN: Lines = &[
    "I took {n} naps today. Busy day.",
    "{n} naps. Still tired.",
    "Slept {times} today and I could go again.",
];

// Learning.

pub const TRICKS: [&str; 11] = [
    "I learned to hop. Hop!",
    "Learned to spin. I feel sick.",
    "I can do a FLIP.",
    "I learned how to be a puddle. You just stop trying.",
    "Learned how to be tall. Finally.",
    "I can wave now. I waved at everything.",
    "I learned to shake. It got everywhere.",
    "I can juggle. It's bits of me, so I really can't drop them.",
    "I can be two guys now. We get along.",
    "Learned to bow. Thank you, thank you.",
    "I learned to stomp. Sorry about the noise.",
];
pub const LEARNED: Lines = &[
    "I'm good at {trick} now. You saw it.",
    "You taught me {trick}. Took me three tries.",
    "I've got {trick} down now. Ask me any time.",
    "You kept petting me for {trick}, so I guess that's my thing.",
    "Learned something today. It's {trick}. I'm not stopping.",
];
pub const LEARNED_MORE: Lines = &["I learned {n} tricks in one day. My head's full.", "{n} new tricks today. I should join a circus."];

// Being something else.

pub const TURNED: Lines = &[
    "You turned me into {shape}. I look great.",
    "I'm {shape} now. Didn't ask for it, but I'm into it.",
    "Today I'm {shape}. Don't make it weird.",
    "Got turned into {shape}. It tickled.",
    "I was {shape} today. The feet are different.",
    "So I'm {shape}. OK.",
    "You wanted {shape}, so I'm {shape}. Same guy, though.",
    "I turned into {shape} and walked around so everyone could see.",
    "Being {shape} is hard. I keep bumping into things.",
];
pub const TURNED_OFTEN: Lines = &[
    "I was {n} different things today. Pick one!",
    "You kept changing me. I forgot what I am.",
    "I changed {times} today. I'm so dizzy.",
    "First I was one thing, then another thing, then another thing. Long day.",
];
pub const HOME_AGAIN: Lines = &[
    "Back to being a blob. Feels good.",
    "I'm just ink again. Took the costume off.",
    "I'm me again. I missed it.",
];
pub const STILL: Lines = &[
    "Still {shape}. Still good at it.",
    "I've been {shape} for a while now. I think I'm better at it than the real ones.",
    "Another day of being {shape}.",
    "I'm {shape}, in case anyone forgot.",
];

// Mischief and exploring.

pub const CAUGHT: Lines = &[
    "I was sneaking up on something and you caught me. Rude.",
    "Got caught today. I wasn't doing anything.",
    "You moved the mouse right when I was about to do something.",
    "I almost got away with it today. ALMOST.",
    "You saw me. I saw you see me. I walked away.",
    "I had a whole plan and you ruined it.",
];
pub const GOT_AWAY: Lines = &[
    "I did something today and you didn't notice. Ha.",
    "I got away with it. I'm not saying what.",
    "Did a bad thing. Small one.",
    "I messed with something while nobody was looking. It's fine.",
];
pub const WALL: Lines = &[
    "Climbed up the side of the screen. No reason.",
    "I went all the way up the edge today. My arms hurt. I don't have arms.",
    "Walked up the wall. Bet you can't do that.",
    "I climbed the wall today and looked down at all your stuff.",
];
pub const ROOF: Lines = &[
    "Hung upside down from the top of the screen. All my ink went to my head.",
    "Walked on the ceiling today. Everything else was upside down.",
    "I was on the ceiling for a while. Nothing up there.",
    "I went to the very top of the screen. It's dusty.",
];
pub const HID: Lines = &[
    "Hid behind a window for a while.",
    "I was hiding today. Really good spot.",
    "I stood behind a window with just my eyes out. You can't prove it was me.",
    "Hid. Got bored. Came out.",
    "There's more windows behind the windows. I'm not going back there.",
];

// The hours.

pub const LATE: Lines = &[
    "You were up past {hour}. Go to bed.",
    "It's past {hour}. I'm only up because you are.",
    "We stayed up until after {hour}. I can't feel my eyes.",
    "It got to {hour} and you were still clicking stuff.",
    "Really late now. It's just us and the fan.",
    "You should be asleep. So should I.",
    "It's so late that it's early.",
    "I yawned about ten times and you didn't take the hint.",
];
pub const EARLY: Lines = &[
    "You were up SO early. Why?",
    "It was probably still dark when we started.",
    "Early start today. I had one eye open.",
    "We got up before everybody. I don't know what for.",
];
pub const BUSY: Lines = &[
    "You worked all day. I watched.",
    "Long day. You typed and I stood around.",
    "You were busy today, so I tried to be quiet.",
    "I don't know what you're working on, but there's a lot of it.",
    "So much typing today.",
    "You've been here for hours. Drink some water.",
    "You had a lot going on today. I stayed out of it.",
    "We worked really hard today. You more than me.",
    "Long one today. I sat down pretty early.",
    "You didn't stop all day. I stopped a few times.",
    "Lots of clicking today. My ears hurt. Do I have ears?",
];
pub const AWAY: Lines = &[
    "The computer was off for {days} days. I slept the whole time.",
    "It's been {days} days. I didn't touch anything.",
    "I went to sleep and it was {days} days later. Good nap.",
    "Nobody turned anything on for {days} days. I'm very well rested.",
    "{days} days! Where'd you go? Was it nice?",
    "I missed {days} days. Did anything happen?",
];

// Company.

pub const DANCED: Lines = &[
    "You put music on, so I danced.",
    "I danced today. I didn't even check if anyone was looking.",
    "There was a good song on and my feet just went.",
    "I danced, and then the music stopped and I just stood there.",
    "I only know one dance, but I do it a lot.",
    "Good music today. I went nuts up there.",
    "I danced so hard I had to sit down.",
];
pub const PLAYED: Lines = &[
    "Played with my ball. It's a good ball.",
    "The ball keeps falling off things. I keep going to get it.",
    "You threw the ball and I got it. I always get it.",
    "I kicked the ball and it came back. We did that for a while.",
    "I had the ball, then I didn't, then I had it again.",
    "Ball today. Ball tomorrow too, I hope.",
];
pub const FOCUSED: Lines = &[
    "We did the timer today. I didn't say a word.",
    "You worked and I drank my ink. Good team.",
    "Sat with you while you worked. I finished my whole drink.",
    "We focused today. I stared at you a bit, but mostly I focused.",
    "You set the timer and we actually did it.",
];

// The kind of day it is.

pub const MONDAY: Lines = &[
    "It's Monday. Who asked for that?",
    "Monday again.",
    "Mondays are long. I checked and it was still Monday.",
    "It was Monday all day.",
    "I don't have a job and I still don't like Mondays.",
];
pub const MIDWEEK: Lines = &[
    "It was Tuesday. That's all I've got on Tuesday.",
    "Wednesday already. Or only Wednesday. I can't tell.",
    "Thursday's basically Friday. It's not, but still.",
];
pub const FRIDAY: Lines = &[
    "It's FRIDAY.",
    "Friday! I walked a bit faster today.",
    "It's Friday. You can close some windows. Not mine.",
    "Friday was good. Fridays are always good.",
    "Finally Friday. I did nothing all week and I'm exhausted.",
];
pub const WEEKEND: Lines = &[
    "It's the weekend and you came to see me anyway.",
    "No work today. I didn't do any on the other days either.",
    "It's the weekend. I'm not walking anywhere I don't have to.",
    "Weekends are quieter. I like them.",
    "Weekend. More time for me.",
    "You don't have to do anything today. I'm not going to.",
];
pub const MONTHS: [Lines; 12] = [
    &["It's January. I'm staying inside.", "January feels like it's been going on for months."],
    &["February's short. Good for February.", "It's February. I don't know what happens in February."],
    &["March. I can hear wind. Might be the fan.", "It's March already. What did we even do?"],
    &["April. I think it's raining. I can't see out, I'm just guessing.", "It's April. I like saying April."],
    &["It's May. You should go outside. I'll be here.", "May's nice, I hear."],
    &["It's June. Seems early for June.", "Half the year's gone. I've mostly been on a window."],
    &["July. I might melt. I can do that.", "It's July. The computer's warm and so am I."],
    &["August. Didn't feel like walking. Walked anyway.", "Nobody does anything in August. Finally, my month."],
    &["September. Everyone's acting serious again.", "It's September. Smells like pencils. I've never smelled a pencil."],
    &["October's good. It's dark, and so am I.", "It's October. I'm ready to be scary."],
    &["November's grey. I'm darker than that.", "It's November. Stay inside with me."],
    &["It's December. I want presents. Files are fine.", "December! There are lights on things."],
];

// Quiet days. These have to last, because some days nothing happens at all.

pub const QUIET: Lines = &[
    "Nothing happened today. I sat down.",
    "Watched the clock change. It did it again after that.",
    "I followed the mouse around for a while. It never says hi.",
    "Counted the corners on a window. Still four.",
    "Saw myself in a dark bit of the screen. Looking good.",
    "I leaned on a button and nothing happened.",
    "There was a little circle spinning. I watched it until it was done.",
    "Walked left. Walked right. That was about it.",
    "The screen got darker and then brighter. I didn't do it.",
    "I tried to count your icons and lost track.",
    "Stood really still and pretended to be an icon. Nobody clicked me.",
    "What's behind the screen? I keep meaning to check.",
    "The fan came on. Loud guy.",
    "I had an idea today, but I forgot it.",
    "There's an empty bit of the screen I like. I just stood in it.",
    "I sat next to a scroll bar. It goes up and down all day. Rough.",
    "Is the wallpaper a window? I can't stand on it.",
    "Practised my jump. It's the same.",
    "The bin's just sitting there. I know what's in it.",
    "The computer hummed all day. Same song.",
    "I tried to read something, but I was standing on the words.",
    "You're really big. I noticed that again today.",
    "I guarded the edge of the screen. Nobody came.",
    "Tried not to blink. Got to about four.",
    "I made a list of everything I own. Two feet.",
    "I was quiet today. You're welcome.",
    "I think the cursor sleeps when you do. Haven't caught it yet.",
    "There's a warm spot on the screen. I'm not telling you where.",
    "I was going to do something today, but then I sat down.",
    "Thought I heard my name. I didn't.",
    "Found a speck of dust. We looked at each other.",
    "I want a hat.",
    "I walked backwards for a while to see what that's like.",
    "Everything here is flat except me.",
    "I said good morning to all the windows. Nothing.",
    "I can't whistle. Found that out today.",
    "Did some standing. Did some more standing.",
    "Watched the cursor for a while. You move it around a lot for no reason.",
    "I stepped on my own foot today.",
    "Hummed a bit. Didn't know I could hum.",
    "I'm pretty sure the taskbar moved. Nobody believes me.",
    "Went for a long walk. It was about this far.",
    "I tried to scratch my back. Can't reach.",
    "Boring day. I liked it.",
    "I was going to clean up, but it's not my computer.",
    "Sat on a ledge with my feet hanging off. That was the whole afternoon.",
    "I checked if I'm still the only one of me. I am.",
    "There was a noise. It was me.",
    "I looked for bugs today. Didn't find any. I was hungry.",
    "Somebody should dust up here.",
    "I tried to lift a window. They're heavier than they look.",
    "I made up a game where you stand still. I'm winning.",
    "The cursor got really close to me today and then it left.",
    "Didn't learn anything today.",
    "Did you know there's a clock down there? It's always going.",
    "I kept thinking it was some other day.",
];

// How a page ends.

pub const ENDINGS: Lines = &[
    "Anyway. Good night.",
    "That's it.",
    "OK, bye.",
    "Going to sleep now.",
    "More tomorrow.",
    "I'm tired.",
    "Good day, I think.",
    "Don't read this.",
    "If you're reading this, stop.",
    "You were nice today.",
    "I'd do today again.",
    "Eight out of ten.",
    "Nine out of ten. Could've used more food.",
    "I like it here.",
    "I like you. Don't show this to anyone.",
    "My foot hurts from writing.",
    "I ran out of page.",
    "What's for breakfast?",
    "I drew you here, but it came out bad.",
    "I forgot the rest.",
    "That's all I remember.",
    "There was more, but I'm lying down now.",
    "The middle was the best part.",
    "Nobody tell the cursor.",
    "This is getting long.",
    "Night.",
    "See you tomorrow.",
    "Same again tomorrow, please.",
    "I smudged this bit. Sorry.",
    "True story.",
    "You had to be there. You were there.",
    "I'm writing this lying down.",
    "Wish me luck tomorrow.",
    "It's quiet now.",
    "I could eat.",
    "Write that down. Oh, I just did.",
    "Not bad for someone with no hands.",
    "I'm going to go stand somewhere.",
    "Tomorrow I'm trying something big.",
    "Ask me about it some time.",
    "I need a bigger notebook.",
    "No regrets.",
    "That's not a tear, that's ink.",
    "Still the best looking thing on this screen.",
    "Somebody has to write this stuff down.",
    "OK, that's enough for today.",
    "I need a nap after that.",
    "I'll think about it in bed.",
    "You did good today.",
    "Love, me.",
    "Thanks for having me.",
    "I'm keeping this page.",
    "Turn the light off when you go.",
    "Bye for now.",
];

/// Said on the first page, before there is a day to write about.
pub const BLANK: &str = "Nothing yet. Give me a minute.";
