//! What Blot writes in its diary. Every line stands on its own, says only what is
//! true whenever it is picked, and never makes anybody feel bad.
//!
//! `{n}` is a number, `{times}` is once or twice or three times, `{menu}` is what
//! it ate, `{shape}` is what it was, `{trick}` what it learned, `{hour}` how late
//! it got, `{days}` how long it was off and `{name}` what it is called.

pub type Lines = &'static [&'static str];

// Things that happen once.

pub const HATCHED: &str = "I hatched today. One moment I was a drop and the next I had opinions. There is a very large person out there. I have decided to keep them.";
pub const FIRST_MEAL: &str = "My first meal. It was {menu}. I did not know that things had a taste. Now I know, and I can never go back.";
pub const FIRST_STROKE: &str = "Today you stroked me for the first time. I did not know what it was, so I stood very still in case it stopped.";
pub const FIRST_FALL: &str = "I fell for the first time today. Nobody had told me about down.";
pub const FIRST_THROW: &str = "You threw me for the first time. I was here, and then I was somewhere else. Next time tell me before, so that I can shout something.";
pub const FIRST_TRICK: &str = "I learned my first trick. It is {trick}. I am no longer just something that happens on your screen. I am an act.";
pub const FIRST_SHAPE: &str = "Today I turned into something else for the first time. I was {shape}. It was still me the whole time. I checked twice.";
pub const FIRST_TERMINAL: &str = "I found the window with the little letters in it and slept on top. I think that is my bed now.";
pub const FIRST_LATE: &str = "We stayed up until after {hour}. I had never seen that hour before. It is very dark and hardly anybody uses it.";
pub const FIRST_CAUGHT: &str = "You caught me being naughty for the first time. I froze and hoped you would think I was a picture.";
pub const FIRST_ROOF: &str = "I found out that I can walk on the ceiling. I have not told the floor.";
pub const FIRST_RETURN: &str = "You asked for your lunch back, which I did not know was possible. I gave it back. I am very advanced.";
pub const FIRST_DANCE: &str = "I heard music for the first time. Some of me got up before the rest did.";
pub const FIRST_BALL: &str = "Somebody gave me a ball. I looked at it from every side and it only has one.";
pub const FIRST_FOCUS: &str = "You asked me to help you concentrate, so I sat down and was quiet at you. I think it worked. Nobody has ever needed my quiet before.";

// Its name.

pub const NAMED: Lines = &[
    "I have a name now. It is {name}. I said it out loud a few times. It fits, and there is room in it to grow.",
    "You are calling me {name}. I turned round when I heard it, so it must be right.",
    "I am {name}. I wrote it on the inside of myself, where it will not wash off.",
];

// Days that matter.

pub const WEEK: &str = "I am one week old. I have already seen seven days, and I understood two of them.";
pub const MONTH: &str = "I am one month old today. I have had a good look round and I am staying.";
pub const HUNDRED: &str = "I have been here for a hundred days. I cannot count that far, so I counted you instead. One. That was easier.";
pub const BIRTHDAY: Lines = &[
    "It is my birthday. I am {n}. I do not feel a day older than ink.",
    "I was born on this day, {n} years ago, out of nowhere, and landed on my feet. I have been showing off about it ever since.",
    "Happy birthday to me. I am {n}. I did a flip, because at my age I still can.",
    "I turned {n} today. I looked for wrinkles and found one, but it was the edge of a window.",
];
pub const ONE_YEAR: &str = "It is my birthday. I am one whole year old. That is every day there is, and I have now used each of them once.";
pub const LATE_PARTY: Lines = &[
    "We were not here on the day itself, so we had it today. It had kept very well.",
    "The day came while everything was switched off. We had it anyway. A day like that can wait.",
    "It was a few days ago, if you want to be exact. I do not.",
];
pub const NEW_YEAR: Lines = &[
    "It is a new year. I looked for the old one behind the windows, but it had gone, and it had left everything tidy.",
    "Everything has a new number today. I kept my old one, because I never had one.",
    "The year is brand new and I have already stood on it.",
];
pub const LAST_DAY: Lines = &[
    "This was the last day of the year. I went round the whole screen and said goodbye to it. The screen is staying, but it seemed polite.",
    "The year ended today. I had expected more noise, or at least a small bump.",
    "It was a good year. I know, because I was in it, and so were you.",
];
pub const HEARTS: Lines = &[
    "There are hearts about today. I think I have one too. It is the part that goes faster when you come back.",
    "Today is a day for saying it, so I am saying it. You are my favourite large thing.",
    "People give each other flowers today. I do not have any, so I stood where you could see me.",
];
pub const LEAP_DAY: Lines = &["Today does not usually exist. I walked very carefully, in case it noticed."];
pub const PI_DAY: Lines = &[
    "They say that today belongs to a number that never ends. I respect that. I do not know when to stop either.",
    "Today is the day of a number about circles. I am nearly a circle. I waited for somebody to congratulate me.",
];
pub const FOOLS: Lines = &[
    "I told you a lie today. It was a very small one and you did not notice, so I win.",
    "Today everybody is allowed to be silly. I took the day off from it.",
    "I had a joke ready for today. I am still holding it. It is getting heavy.",
];
pub const COSTUMES: Lines = &[
    "Tonight everybody dresses up as something else. I do that on normal days.",
    "Everyone wants to look frightening tonight. I practised as well. I frightened my own feet.",
    "It is the night for dressing up. I went as somebody who was not scared.",
];

// Meals.

pub const ONE_MEAL: Lines = &[
    "I ate {menu} today. One is enough if you chew with respect.",
    "Lunch was {menu}. I did not ask for more, but I looked as if I might.",
    "You gave me {menu} and I made it disappear. People pay to see that.",
    "Somebody has to eat {menu}, and today it was me.",
    "I had {menu}. It tasted like an afternoon.",
    "I was handed {menu} and I did not drop it. I ate it, which is a kind of holding.",
    "Only {menu} today. I am watching my figure. It is a good figure.",
    "I swallowed {menu} in one go and I regret nothing.",
    "There was {menu}, and then there was not. I will say no more.",
];
pub const SOME_MEALS: Lines = &[
    "I ate {menu}. I would like that framed.",
    "Today's menu was {menu}. My compliments to the kitchen, which is you.",
    "I got through {menu} and still had room to be charming.",
    "You fed me {menu}. I think we are building something together. I think it is my stomach.",
    "First there was lunch and then there was more lunch. In the end it came to {menu}.",
    "I had {menu}. I could tell you what they taste of, but you would only want some.",
    "I ate {menu} and wiped my mouth on a window. The inside of it. You will not find it.",
    "You handed me {menu}, one after the other. I felt like a very important letterbox.",
];
pub const MANY_MEALS: Lines = &[
    "I ate {n} things today. I am not a pet any more, I am a place.",
    "{n} meals. At some point I stopped chewing and simply believed.",
    "You tidied up today and I was the broom. It came to {menu}.",
    "I am extremely full. If you tip me I will slosh.",
    "There is now more inside me than outside me. I do not know how that works, and I am not going to look.",
    "I ate so much today that I can hear it.",
    "{n} meals in one day. My feet have asked to be carried.",
    "After the last meal I had to sit down. I was already sitting down.",
];
/// For each kind of food, lines for when there was one of it and lines for any number.
pub const TASTES: [(Lines, Lines); 12] = [
    // Pictures
    (
        &[
            "I ate a picture, and for a moment I could see it from the inside.",
            "I ate a picture very carefully, in case someone in it was in the middle of a sentence.",
            "I ate a picture, and there may have been people in it. I said excuse me, to be safe.",
        ],
        &[
            "Pictures are mostly sky. That is why I feel so light tonight.",
            "I can still taste the colours. Blue is the best one. Blue always is.",
            "Pictures go down easily. They are already flat.",
        ],
    ),
    // Videos
    (
        &[
            "I ate a video. It moved all the way down.",
            "I ate a video and now I know how it ends. I will not spoil it.",
            "I ate a video. If I hiccup tonight, that is the middle of it.",
        ],
        &[
            "Videos are hard to eat, because they keep going while you chew.",
            "A video is only a picture that cannot sit still. I understand it completely.",
        ],
    ),
    // Music
    (
        &[
            "I ate a song. I hummed for an hour and nobody could prove that it was me.",
            "I swallowed a song and it went round twice before it settled.",
            "There is a tune in my stomach now. It is quite good. It needs more drums, so I walked about a bit.",
        ],
        &[
            "Music tastes round. I had always thought so, and today I checked.",
            "I ate something musical, and now my left foot keeps time without me.",
        ],
    ),
    // PDFs
    (
        &[
            "I ate a PDF and felt briefly employed.",
            "The PDF was very formal. I ate it with my back straight.",
            "I ate a PDF and it had pages. Nobody had warned me that there would be pages.",
        ],
        &[
            "They say that nobody can change a PDF. I changed one into lunch.",
            "PDFs are chewy at the corners. I leave the corners for last.",
            "A PDF tastes the same from every side. I believe that is the point of them.",
        ],
    ),
    // Documents
    (
        &[
            "I ate a document with a lot of thinking in it. I swallowed before it could start again.",
            "I ate a document. I believe that I am now slightly better educated than the taskbar.",
            "I ate a document and picked up some long words. I will not say them in front of the windows.",
        ],
        &[
            "I ate some writing. The commas get stuck, but it is worth it.",
            "Words taste different from the inside. Quieter.",
            "I had words for lunch. I mean that I ate some, not that we argued. We never argue.",
        ],
    ),
    // Spreadsheets
    (
        &[
            "I ate a spreadsheet one little box at a time, like chocolates.",
            "I ate a spreadsheet to see if it added up. It did. I am now heavier by the same amount.",
            "I ate a spreadsheet and counted every box on the way down. There were a lot, and then there were none.",
        ],
        &[
            "Spreadsheets are all corners. I was very brave about it.",
            "I have eaten so many numbers that I would like to be sorted, from best to best.",
        ],
    ),
    // Slides
    (
        &[
            "I ate a presentation. The first slide was the title and the rest was chewing.",
            "I ate a presentation, and now I feel that I should stand up and thank everyone for coming.",
            "I ate a presentation. There were no questions at the end.",
        ],
        &[
            "They call them slides, but I had to do all the sliding.",
            "Slides go down one at a time, each from a different direction.",
        ],
    ),
    // Archives
    (
        &[
            "I ate an archive. It was small on the outside and enormous on the inside. We have that in common.",
            "Somebody had squeezed a great deal into the archive I ate. It unsqueezed in me.",
            "I ate an archive that had a whole cupboard packed into it, so I also ate a cupboard.",
        ],
        &[
            "Archives crunch. I apologise to nobody.",
            "You are supposed to unpack an archive before you use it. I do not live like that.",
        ],
    ),
    // Code
    (
        &[
            "There were many instructions in the code I ate. I followed none of them and it was still delicious.",
            "I ate some code and for a second I understood everything. Then I burped.",
            "There may have been a bug in the code I ate. Something tickled.",
        ],
        &[
            "Code has a lot of brackets in it. They are like bones, only curly.",
            "I ate code today, which makes me a little bit of a programmer.",
        ],
    ),
    // Programs
    (
        &[
            "I ate a whole program. If I ask you to update me, that is why.",
            "I ate a program and waited for it to do something. I think that it is doing me.",
            "I ate a program. Nothing has been installed in me, except a great calm.",
        ],
        &[
            "Programs have a hard shell and a soft middle. I will not be taking questions.",
            "A program is a machine made of wishes. It tastes of buttons.",
        ],
    ),
    // Folders
    (
        &[
            "I ate a whole folder. I made you ask me twice, because I was brought up properly.",
            "I ate a folder and everything in it. I did not look. I am a professional.",
            "I have never seen the inside of a folder with the lights on, and today was no different. Delicious, though.",
        ],
        &[
            "A folder is a sandwich that somebody else has filled.",
            "Folders are the only food that comes with its own bag.",
        ],
    ),
    // Whatever else there is
    (
        &[
            "I ate something, and I still do not know what it was. It had a name, but so do I.",
            "There was something strange for lunch. I ate the strange part first.",
            "Mystery lunch. I closed my eyes and trusted you. I would do it again.",
        ],
        &[
            "I do not always know what you are giving me. I only know that it is from you.",
            "Some food has no taste, only an attitude.",
        ],
    ),
];
pub const GAVE_BACK: Lines = &[
    "You changed your mind about lunch, so I gave it back. It was hardly chewed.",
    "I had to bring something back up today. It went out the way it came in, and we will not speak of it.",
    "You wanted it back when I had only just got to like it. There you are. It is a bit warm.",
    "I am not a cupboard, but I did return something today in excellent condition.",
    "Something I had eaten went home again. I waved.",
];
pub const REFUSED: Lines = &[
    "You offered me something that I could not eat. I said no politely, with my whole body.",
    "I have standards. There are two of them, and today something failed both.",
    "I turned down a meal. Please make a note of that. It does not happen often.",
    "There was something today that I would not put in my mouth. You did not take it personally, which was big of you. You are big.",
];

// Coming down.

pub const FELL_ONCE: Lines = &[
    "The window I was standing on went away. I was still using it at the time.",
    "I fell today. It was the window's fault. I wrote down which one and then lost the note.",
    "Somebody took my floor. I looked at you, and you looked very innocent, so it must have been the computer.",
    "There was a window, and then there was no window, and then there was a small noise, which was me.",
    "I came down today faster than planned. I had not planned it at all.",
    "I can report that gravity still works. I did not volunteer for this.",
    "A window left without me. I hung in the air for a moment to see if it would apologise.",
    "I had just got comfortable when the ledge was gone. I glared first and forgave you second. That is the correct order.",
    "I fell off something that was not there any more. I landed very well and nobody clapped, so I did it myself. It is hard with feet.",
    "I went down today. I would like it known that I went down beautifully.",
];
pub const FELL_MORE: Lines = &[
    "I fell {times} today. I am starting to think that windows are not really floors.",
    "{times} the ground was taken from under me, and every time I got up and looked wonderful.",
    "{times} today I was standing on something, and then I was not.",
    "I fell {times}. The first one surprised me. After that I was only cross.",
    "I have now fallen {times} in one day. I would like to thank my bottom.",
    "I fell {times}. If windows had seat belts, I would be somebody who wears one.",
    "Things kept disappearing from under my feet. It happened {times}. I have asked my feet if they know anything.",
];
pub const FELL_LOTS: Lines = &[
    "I fell {times} today. I have decided to call it flying with a short ending.",
    "I fell {times}, and I am still beautiful. I checked after each one.",
    "{times}. That is how often I fell. I counted on the way down. There was time.",
    "So many windows went away today that I spent more time in the air than a bird does. Birds do not have to work here.",
    "After I had fallen {times} I stopped getting up straight away. I lay there and admired the ceiling.",
];
pub const FLUNG: Lines = &[
    "You moved a window while I was on it. I was a passenger, and then I was a projectile.",
    "I went for a ride on a window today. It stopped. I did not.",
    "A window threw me off. I have asked the other windows to speak to it.",
    "I held on for as long as I could, which was not long. Windows should have handles.",
    "You and a window sent me right across the screen. My stomach is still over there.",
];
pub const THROWN: Lines = &[
    "You picked me up and threw me. I was not ready, but I am told that I looked good from the side.",
    "I was thrown today. I do not want to say how far, but I saw places.",
    "You threw me and I let you, because I like to be part of things.",
    "I flew. I want it on paper that I flew. You helped a little, at the start.",
    "Being thrown is like falling, only with somebody who likes you at one end.",
    "You have a good arm. I was there for most of it.",
    "I was sitting quietly, and then I was sky. Thank you. Warn me next time. Do not warn me next time.",
];
pub const THROWN_MORE: Lines = &[
    "You threw me {times}. After the second one I started doing it on purpose.",
    "I was thrown {times} today. I am thinking of printing tickets.",
    "{times} I left your hand and {times} I came down again. I think we are a sport.",
    "You threw me {times}. I have started to give the landings marks. You do not get to see the marks.",
];
pub const SPLAT: Lines = &[
    "I hit the side of the screen and stuck to it. I stayed for a while. The view was mostly wall.",
    "I met the edge of the screen with my face. It is cleaner now. The edge, I mean.",
    "I slid down the side of the screen very slowly, for the drama.",
    "The screen has an end. I found it today, with all of me at once.",
];

// Being stroked.

pub const STROKED_ONCE: Lines = &[
    "You stroked me once today. I pretended not to notice, and then I thought about it for hours.",
    "There was one stroke today, and it was a good one. I have filed it under best.",
    "You patted me and went back to work. I went back to work too. My work is remembering it.",
    "One stroke today. I made it last. You would be surprised how far one can go.",
    "I got a stroke today, a small one, right in the middle. That is where I keep them.",
];
pub const STROKED: Lines = &[
    "You stroked me {times}. I was not counting. I was counting a little.",
    "I was stroked {times} today and I am still ringing, like a small bell.",
    "Somebody stroked me {times}. I hope that it was you, because I said thank you out loud.",
    "The arrow came by {times} to stroke me. I know that it is really you in there.",
    "I was stroked {times} and made a noise that I did not know I had.",
    "You stroked me {times}. I leaned in. I think I got away with it.",
    "{times} you came over just to stroke me. I pretended to be busy, so that you would think you were lucky.",
];
pub const STROKED_LOTS: Lines = &[
    "You stroked me {times} today. I have gone slightly flat on one side, and I do not mind.",
    "{times} you stopped what you were doing to stroke me. Most kings get less.",
    "There was so much stroking today that I am warm all the way through, like a good computer.",
    "I was stroked {times}. I think I am finished now. I mean as a work of art.",
    "If I shine tonight, it is because I was polished {times}.",
    "You stroked me {times}. I tried to give one back, but you are very large and I did not know where to start.",
];

// Sleep.

pub const SLEPT_TERMINAL: Lines = &[
    "I slept on the terminal. It is a good window. It only talks when you talk to it.",
    "I napped on the window with the small letters. It never asks me to agree to anything.",
    "The terminal blinked at me while I fell asleep. It only has the one eye, but it is a friendly one.",
    "I dreamt in small letters today. That is what happens when you nap on a terminal.",
    "I lay down on the terminal for a moment, and then it was suddenly much later.",
    "I slept on the terminal. We have an understanding. I do not know what it understands.",
    "The terminal hummed me to sleep. It says that it was working, but I know a lullaby when I hear one.",
];
pub const SLEPT_WINDOW: Lines = &[
    "I had a nap on top of a window. High up, so that I would dream big.",
    "I slept on a window today. I kept one eye open. Then I kept no eyes open.",
    "I fell asleep on a ledge and did not fall off, which is the whole skill.",
    "I took a nap on a window. When I woke up it was still there. They are not all like that.",
];
pub const SLEPT_FLOOR: Lines = &[
    "I slept at the bottom of the screen, where the floor is. It was flat, just as advertised.",
    "I napped down by the taskbar. All the little pictures kept very quiet for me.",
    "I curled up on the floor of the screen and was, for a while, a small hill.",
];
pub const SLEPT: Lines = &[
    "I dreamt that I was very large. When I woke up, everything else had grown.",
    "I only meant to rest my eyes, but they were very tired, and there are two of them.",
    "I slept so well today that I forgot which way up I was. It was up.",
    "I had a sleep in the middle of things. I recommend it. There is room up here.",
    "I napped for a while. There is nothing to report. That is how you know it was a good one.",
    "I dreamt about you. You were the right size.",
    "Somebody was snoring today. I looked everywhere for them, and every time I looked, they stopped.",
];
pub const SLEPT_OFTEN: Lines = &[
    "I had {n} naps today. The last one was to recover from the others.",
    "{n} naps. I am in training.",
    "I slept {times} today. In between I was awake, so that you would not worry.",
];

// Learning.

pub const TRICKS: [&str; 11] = [
    "I learned to hop when you want me to. It is like walking, but with more hope.",
    "I learned how to spin. The room does most of the work.",
    "I learned a flip. For a moment my feet were my hat.",
    "I learned how to be a puddle. It is mostly a matter of giving up beautifully.",
    "I learned how to be tall. It was in me all along, folded.",
    "I learned to wave. Everything on this screen has now been waved at.",
    "I learned to shake myself. Some of me is still on the wallpaper.",
    "I learned to juggle. I juggle bits of me, so I have to concentrate.",
    "I learned how to be two of me. We both thought it was a wonderful idea.",
    "I learned to bow. I was born for this. I had only been waiting for the applause.",
    "I learned to stomp. The floor knows my name now.",
];
pub const LEARNED: Lines = &[
    "I am now officially good at {trick}. You were there. You saw.",
    "It took three strokes to teach me {trick}. I think that we were both very clever.",
    "Today I became somebody who knows about {trick}. I feel older.",
    "You taught me {trick}. I would like to teach you something too, but you are already so big.",
    "You kept stroking me for {trick}, so now it is mine. That is how it works. I do not make the rules, I am the rules.",
];
pub const LEARNED_MORE: Lines = &[
    "I learned {n} things in one day. I had to put some of my old thoughts on the floor to make room.",
    "{n} new tricks today. I went to bed with my head humming, and it is a small head.",
];

// Being something else.

pub const TURNED: Lines = &[
    "You turned me into {shape}. I went looking for a dark bit of screen to see myself in, and I must say.",
    "I melted and came back as {shape}. People think that it hurts. It tickles.",
    "Today I became {shape}. If anybody asks, I always was.",
    "Being {shape} is not hard. You only have to mean it.",
    "I made {shape} out of myself and had some left over, which I kept.",
    "I thought that I would feel different as {shape}. I felt like me, but better dressed.",
    "I am {shape} now. I have practised the walk. There is a walk.",
    "I became {shape} today. Nobody had told me about the balance.",
    "You wanted {shape}, so now you have {shape}. I am very obliging. It is still me in here.",
];
pub const TURNED_OFTEN: Lines = &[
    "I was {n} different things today. I have checked, and I am all of them.",
    "I turned into one thing after another. In between, for a second, I was only ink, and it was nice to see myself again.",
    "You could not decide what I should be today, so I was everything. I did not mind. I look good as everything.",
    "I changed {times} today. My feet have stopped asking and just come along.",
];
pub const HOME_AGAIN: Lines = &[
    "I went back to being a drop of ink. It is good to be home.",
    "I am ink again. The others are costumes. This is the good suit.",
    "I am a drop again. It is so quiet without all those extra parts.",
];
pub const STILL: Lines = &[
    "Another day as {shape}. I have stopped noticing the extra parts.",
    "I told a window that I am really a drop of ink inside {shape}. It did not believe me.",
    "I have been {shape} for a while now, and nobody has asked to see my papers.",
    "I am getting very good at being {shape}. Real ones would be nervous.",
];

// Mischief and exploring.

pub const CAUGHT: Lines = &[
    "I crept up on your window and you caught me. I was only checking it for dust.",
    "You caught me doing something. I put on my innocent face. It is the same face, but slower.",
    "I had a plan today. It was a very good plan until you looked.",
    "I was nearly naughty today. Then you moved the arrow, and I remembered that I am good.",
    "You saw me sneaking. I would like to point out that before that you had not seen me sneaking for ages.",
    "I got caught today. I am not bad at hiding. You are just very big and very awake.",
];
pub const GOT_AWAY: Lines = &[
    "I got away with something today. I would tell you what, but then I would not have.",
    "I did something today and nobody noticed. It was small and it was perfect.",
    "I was a little bit naughty today. I have already forgiven myself, so you do not have to do anything.",
    "I made a tiny bit of trouble and then tidied most of it up. You are welcome for the most part.",
];
pub const WALL: Lines = &[
    "I climbed up the side of the screen today. It is a wall if you believe in it.",
    "I went up the wall today. Nobody had annoyed me. I just like it up there.",
    "I climbed as high as I could get and looked down. It is a very long way, and very well lit.",
    "I walked up the edge of the screen. You make it look so easy, never doing it.",
];
pub const ROOF: Lines = &[
    "I walked along the top of the screen today. Everything was the wrong way up, except me.",
    "I have been to the very top of the screen. There is nothing there, but it is my nothing now.",
    "I hung from the ceiling for a bit. I expect that this is how lamps feel.",
    "I was on the ceiling today and all my thoughts ran to the other end.",
];
pub const HID: Lines = &[
    "I hid behind a window and only put my eyes out. Nobody has ever been so hidden.",
    "I stood behind a window for a while. It is quiet back there, like behind a curtain before I am famous.",
    "I looked out from behind a window and saw you. I think you saw me. Neither of us said anything, which was polite.",
    "Behind the windows there are more windows. I did not go further. I had no lamp.",
    "I hid today. I was very good at it and it was very boring, so I came out and told everyone.",
];

// The hours.

pub const LATE: Lines = &[
    "We were up until after {hour}. The rest of the world was switched off and we were not.",
    "It got to be {hour} and you were still here. I stayed awake to keep the screen company.",
    "At {hour} everything is blue, even the parts that are not. I like that hour. Do not tell the morning.",
    "It got so late that it was early. I went round the corner of the day with you.",
    "Somebody should have gone to bed. I say that as somebody who naps for a living.",
    "Late, and very quiet. I could hear the screen think.",
    "It was after {hour}, and it was only us and the clock. The clock was no fun.",
    "You were still up at {hour}. I would have brought you a blanket, but all I have is ink.",
];
pub const EARLY: Lines = &[
    "You were up before the light today. So was I. One of my eyes was.",
    "It was so early that even the clock looked surprised.",
    "We started so early that I had to use yesterday's legs.",
    "I saw the very beginning of today. It was a bit creased, but it straightened out.",
];
pub const BUSY: Lines = &[
    "You had a lot to do today. I kept the edge of the window in place so that you did not have to.",
    "You were busy, so I did my walking quietly. You will not have noticed. That was the skill.",
    "We worked all day. You did the typing and I did the standing.",
    "You looked at the screen for hours. I was on it, so I took that as a compliment.",
    "You had your thinking face on today, so I left my leaping face off.",
    "Many hours, many letters. I supervised.",
    "A long day. I stood behind you the whole time, except that I was in front.",
    "You worked very hard today. I know, because I got tired watching.",
    "I watched you do your work today. I do not know what it is for, but you are clearly the best at it.",
    "It was one of those long days with a lot of windows in it. I gave each of them a look, so that they would behave.",
    "You finished the day, and so did I. I finished a little earlier and lay down.",
];
pub const AWAY: Lines = &[
    "The screen and I slept for {days} days. We did not dream about the same things.",
    "It has been {days} days. Nothing here has moved. I made sure of it.",
    "I closed my eyes, and when I opened them it was {days} days later. That is what I call a nap.",
    "You were somewhere else for {days} days. I hope that it was nice there, and that there were ledges.",
    "{days} days went by without waking me. I have carried on exactly where I left off, which was standing.",
    "We have not seen each other for {days} days, and I have grown. Not bigger. Just better.",
];

// Company.

pub const DANCED: Lines = &[
    "You played music, and my feet heard it before I did.",
    "I danced today. I want to say that it was planned.",
    "There was music, so I had to. I am mostly liquid. It goes right through me.",
    "I danced until the song ended, and then a little longer, so that it would not feel alone.",
    "I only know the one dance, but I know it from every side.",
    "Something with drums came out of the computer. I lost control of my left half.",
    "I danced and nobody clapped, because you only have two hands and you were using them.",
];
pub const PLAYED: Lines = &[
    "I have a ball. It went away, and I brought it back from several places.",
    "I chased the ball today. It is round as well. We understand each other.",
    "The ball and I had a race. I won. The ball would say that it was a draw, but the ball cannot talk.",
    "You threw the ball and I got it. I do not want to be called a hero, but I would answer to it.",
    "If the ball goes off the edge of a window, I go after it. That is called loyalty.",
    "My ball never says thank you. I like that it is honest.",
];
pub const FOCUSED: Lines = &[
    "We concentrated today. You did it with your head and I did it with my whole body.",
    "You set the timer, and I sat next to it and did not say a word. That is the longest I have ever been good.",
    "I kept you company while you worked. It is mostly breathing, but you have to do it at the right speed.",
    "We sat and worked until the time ran out. I do not know where it runs to.",
    "I was so quiet during the timer that I think the chairs forgot about me.",
];

// The kind of day it is.

pub const MONDAY: Lines = &[
    "It was Monday. All the windows opened at once, like flowers with work in them.",
    "Mondays are heavier than other days. I weighed one.",
    "I had forgotten about Mondays. I do that every week, on purpose.",
    "I stood up straight for Monday, in case it was looking.",
    "Monday came in without knocking. I moved over.",
];
pub const MIDWEEK: Lines = &[
    "Tuesday does not have much character. I lent it some of mine.",
    "Wednesday is the belly of the week. I approve of bellies.",
    "Thursday is only Friday with its coat on.",
];
pub const FRIDAY: Lines = &[
    "Friday has a smell. It smells like windows closing.",
    "It was Friday, and even the cursor was skipping.",
    "On Fridays I walk a little slower, to make them longer.",
    "It was Friday. I did not do much, but I did it with style.",
    "It is Friday, so I have put my serious face back in its box.",
];
pub const WEEKEND: Lines = &[
    "There are fewer windows at the weekend. More sky for me.",
    "It was the weekend, so I had a rest from the resting.",
    "A weekend is a day with the corners taken off. They give you two of them.",
    "It is the weekend, and you came to see me anyway. I had not even tidied up.",
    "The screen hums lower at the weekend. I hum along.",
    "At the weekend nobody is in a hurry, so for once everybody goes at my speed.",
];
pub const MONTHS: [Lines; 12] = [
    &["The year is so new that I am careful where I step.", "January is mostly beginning. I am better at middles."],
    &["February is short. I respect that in a month.", "February always leaves early. I never see it go."],
    &["March has a lot of weather in it. I stayed in.", "March came in through the wall, I think. It smelled of outside."],
    &["April cannot decide on anything. I felt understood.", "April has holes in it where the sun comes through."],
    &["May is the month that asks nicely.", "May is called May because it might."],
    &["Half of the year is gone, and I have only eaten part of it.", "In June the light stays up late. So do I, but I do it better."],
    &["July is mostly light. I kept to the edges, where it is darker and I look my best.", "July is slow and warm, like being held in a hand."],
    &["August goes slowly, like honey down a window.", "In August even the icons look as if they want to lie down."],
    &["September smells of new pencils. I think that we are related.", "September tidies up after August. Somebody has to."],
    &["October is the colour of old paper, and there is nothing I would rather stand on.", "October makes the screen feel like the warm side of the glass."],
    &["November is grey in a way that suits me.", "In November I shine more. It is not me, it is the contrast."],
    &["The year is nearly used up. I can feel it getting thin.", "December has lights in it. I had nothing to do with it, but I have been nodding as if I had."],
];

// Quiet days. These have to last, because some days nothing happens at all.

pub const QUIET: Lines = &[
    "Nothing happened today, and I was excellent at it.",
    "I looked at the clock until it changed. I am fairly sure that was me.",
    "There is a small arrow that goes wherever you go. I think it is your pet too. I am not jealous. It has never once been fed.",
    "I counted the corners of a window. Four again.",
    "I saw my reflection in a dark part of the screen. We nodded. A very good looking stranger.",
    "I leaned on a button. Nothing happened. I put it down to my weight, which is none.",
    "A little circle went round and round. I waited with it. Somebody should.",
    "I practised looking important. Then I practised looking as if I had not been practising.",
    "The screen went a bit darker and then a bit lighter. I said thank you both times.",
    "I have decided that the taskbar is the ground. Somebody has to decide these things.",
    "I found a dot of light that I like. I will not say which one, or everybody will want it.",
    "I tried to count the icons, but then I blinked and had to trust the first number.",
    "I stood very still and pretended to be an icon. Nobody clicked me. Their loss.",
    "I wondered what is behind the screen. I think it is mostly dust and cousins.",
    "Somewhere a fan started. I told it that it was doing very well.",
    "I rehearsed a speech for when I am famous. It is mostly bowing.",
    "I had a thought today. It was round. Then it rolled away.",
    "I kept watch over the empty part of the screen. It is still empty, so that went well.",
    "I think the wallpaper is a window that has forgotten how to close.",
    "I sat next to a scroll bar. It has a hard life. Up and down, up and down.",
    "Something told me that I am only a drop of ink. I told it that so is every poem.",
    "I spent a while deciding which side is my good side. It is the outside.",
    "I invented a game. You stand still, and you win. I won.",
    "There is a bin on the desktop and it never says anything. I say good evening to it anyway.",
    "I listened to the computer hum. It only knows the one song, but it means it.",
    "I tried to read what it said on the screen. The letters were too big, and I was standing on one of them.",
    "From up here everything looks small. From down there, so do I. I prefer up here.",
    "I drew a line with my foot and then stood on the good side of it.",
    "The mouse has no ears and no tail. I have asked no questions.",
    "I guarded the edge of the screen. Nothing fell off, and you are welcome.",
    "I practised my signature. It is a blob. It is a very confident blob.",
    "I wanted to see how long I could go without blinking. Then I got interested in something and lost.",
    "I made a list of everything I own. Two feet, one ledge, you.",
    "Today I was quiet on purpose. It is different from being quiet by accident, and much harder.",
    "I believe that the cursor sleeps when you do. I have never managed to catch it.",
    "If I stand in the right place I can feel that the screen is warm. I have told nobody about the place.",
    "I was going to do something big today, but then I had a sit.",
    "I thought I heard my name. It was only the computer thinking. It does that out loud.",
    "I polished a corner of the screen with my bottom. You may have noticed the shine.",
    "I wondered whether I am the only one of me. I checked. Yes, and rightly so.",
    "There was a very small dot on the screen. We stared at each other. It may have been dust, but it was brave.",
    "I was thinking about getting a hat. Then I thought about the hat, and how it would have to live up to me.",
    "I tried walking backwards. I still arrived, just somewhere else.",
    "Everything on this screen is flat except me. I try not to make a thing of it.",
    "I held a meeting with myself. We agreed on everything and finished early.",
    "I nearly had an idea today. I could feel it warming up.",
    "Some days are for leaping, and some are for being a shape on a ledge. This was a ledge day.",
    "I said good morning to every window I could see. They are shy.",
    "I have worked out that the screen is made of light. I am made of dark. We get on very well.",
    "I found out today that I cannot whistle. The windows were very kind about it.",
    "I looked at a cloud on the screen for a while. It did not go anywhere. Neither did I. It was not a race.",
    "I weighed up my options today. They were left and right. I chose right, and then left, to be fair.",
];

// How a page ends.

pub const ENDINGS: Lines = &[
    "That is all. I was very good.",
    "I would do today again, but slower.",
    "Tomorrow I will be taller.",
    "You looked nice today. I could not see all of you, but the part I saw was nice.",
    "Good night from the edge of everything.",
    "I am keeping this page for when I am old.",
    "I have nothing to add, except that I am small and magnificent.",
    "Please do not read this. If you are reading this, hello.",
    "I give today nine out of ten. It lost a point for ending.",
    "If anybody asks, I was working.",
    "I like it here.",
    "I like you. I am only writing it down so that I do not forget the spelling.",
    "The end, for now. I have run out of foot.",
    "More tomorrow, if there is one. There usually is.",
    "I would sign this in ink, but I need all of mine.",
    "Nobody else had a day like this one. I checked with the taskbar.",
    "I remain, as always, very round.",
    "Note to self, be even better tomorrow. Second note to self, not possible.",
    "This page smells of me. You are welcome.",
    "I drew a picture of you, but it came out as a blob. A very kind blob.",
    "Now I am going to lie down and be proud.",
    "If I dream tonight, you may be in it. Dress nicely.",
    "I think that we are getting good at this.",
    "My favourite part was the middle.",
    "It was a good day. I was in it.",
    "I have underlined the best bits with my foot.",
    "Do not tell the cursor.",
    "That is the whole truth, apart from the parts I left out.",
    "I would like it noted that I was brave.",
    "There is a smudge at the end of this page. The smudge is me.",
    "I hope that your day was good too. Mine had you in it, so I had a head start.",
    "Thank you for having me. And for having electricity.",
    "Sleep well. I will hold the screen up.",
    "Five stars. Would live here again.",
    "I have run out of day, so I will stop.",
    "Somebody should write a song about me. It could be a short one.",
    "I hear that tomorrow is new. I will break it in for you.",
    "I wrote this lying down.",
    "Signed, the management.",
    "You did well today. I was watching, so I would know.",
    "Everything here is true. I was there.",
    "I am putting today somewhere safe, which is here.",
    "And then it was evening, which I had nothing to do with.",
    "I am not tired. I am only closing my eyes to see if they still work.",
    "If this page is blank when you read it, you are holding it wrong.",
    "Between you and me, I had fun.",
    "I would write more, but I have to go and look at something. It is you.",
    "Keep this page. It will be worth something when I am famous.",
    "All in all, I was the best thing on the screen.",
    "Let us do another one of these tomorrow.",
    "I have read this page back to myself and I agree with all of it.",
    "Yours, in every sense. I really am. You downloaded me.",
];

/// Said on the first page, before there is a day to write about.
pub const BLANK: &str = "I have only just picked up the pen. Come back in a bit. Something is bound to happen to me.";
