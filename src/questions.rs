// Ten hardcoded questions.

pub struct Question {
    pub question: &'static str,
    pub answers: [&'static str; 4],
    pub correct_answer: char,
    pub money_earned_if_answered: &'static str,
    pub lifeline_fifty_fifty_hide: [char; 2],
    pub lifeline_call_answer: &'static str,
    pub lifeline_audience_answer: &'static str,
}

/// The answer letter ('A'..='D') for an answer button index.
pub fn answer_letter(index: usize) -> char {
    (b'A' + index as u8) as char
}

/// The answer button index (0..=3) for an answer letter ('A'..='D').
pub fn answer_index(letter: char) -> usize {
    (letter as u8 - b'A') as usize
}

impl Question {
    /// The index of the correct answer button.
    pub fn correct_index(&self) -> usize {
        answer_index(self.correct_answer)
    }
}

pub const QUESTIONS: [Question; 10] = [
    Question {
        question: "Which of these names is not in the title of a Shakespeare play?",
        answers: ["Hamlet", "Romeo", "Macbeth", "Darren"],
        correct_answer: 'D',
        money_earned_if_answered: "£100,000",
        lifeline_fifty_fifty_hide: ['A', 'B'],
        lifeline_call_answer: "I know that Hamlet and Romeo\n are but Darren looks like\n it could be the one that is not.",
        lifeline_audience_answer: "The audience has voted:\nA: 2%\nB: 7%\nC: 38%\nD: 53%",
    },
    Question {
        question: "What sort of animal is Walt Disney's Dumbo?",
        answers: ["Deer", "Rabbit", "Elephant", "Donkey"],
        correct_answer: 'C',
        money_earned_if_answered: "£200,000",
        lifeline_fifty_fifty_hide: ['A', 'D'],
        lifeline_call_answer: "Dumbo was the Elephant,\n wasn't it?",
        lifeline_audience_answer: "The audience has voted:\nA: 7%\nB: 3%\nC: 80%\nD: 10%",
    },
    Question {
        question: "What does the word loquacious mean?",
        answers: ["Angry", "Chatty", "Beautiful", "Shy"],
        correct_answer: 'B',
        money_earned_if_answered: "£300,000",
        lifeline_fifty_fifty_hide: ['C', 'D'],
        lifeline_call_answer: "Hmm, I don't know... But\n if I had to guess I would\n say chatty.",
        lifeline_audience_answer: "The audience has voted:\nA: 3%\nB: 87%\nC: 4%\nD: 6%",
    },
    Question {
        question: "The Ancient Incan Ruins Of Machu Picchu Are In Which Country?",
        answers: ["Peru", "Argentina", "Chile", "Mexico"],
        correct_answer: 'A',
        money_earned_if_answered: "£400,000",
        lifeline_fifty_fifty_hide: ['C', 'D'],
        lifeline_call_answer: "I saw this on Discovery channel\n - it's in Peru.",
        lifeline_audience_answer: "The audience has voted:\nA: 51%\nB: 30%\nC: 13%\nD: 21%",
    },
    Question {
        question: "Construction of which of these famous landmarks was completed first?",
        answers: ["Empire State Building", "Royal Albert Hall", "Eiffel Tower", "Big Ben Clock Tower"],
        correct_answer: 'D',
        money_earned_if_answered: "£500,000",
        lifeline_fifty_fifty_hide: ['A', 'B'],
        lifeline_call_answer: "To be honest, I really don't know.\n My wild guess is the Eiffel Tower.",
        lifeline_audience_answer: "The audience has voted:\nA: 9%\nB: 7%\nC: 24%\nD: 62%",
    },
    Question {
        question: "What is the Celsius equivalent of 77 degrees Fahrenheit?",
        answers: ["15", "20", "25", "30"],
        correct_answer: 'C',
        money_earned_if_answered: "£600,000",
        lifeline_fifty_fifty_hide: ['D', 'B'],
        lifeline_call_answer: "I think that 100 F is about 30 in\n celsius. So I will say 15.",
        lifeline_audience_answer: "The audience has voted:\nA: 11%\nB: 21%\nC: 59%\nD: 9%",
    },
    Question {
        question: "The word \"aristocracy\" literally means power in the hands of whom?",
        answers: ["The few", "The best", "The barons", "The rich"],
        correct_answer: 'A',
        money_earned_if_answered: "£700,000",
        lifeline_fifty_fifty_hide: ['B', 'C'],
        lifeline_call_answer: "I know it's not the best. I think\n it's the few or the rich.",
        lifeline_audience_answer: "The audience has voted:\nA: 85%\nB: 3%\nC: 27%\nD: 16%",
    },
    Question {
        question: "A sports team playing in its own arena is said to have what type of advantage?",
        answers: ["Homecoming", "Home depot", "Home court", "Home sweet home"],
        correct_answer: 'C',
        money_earned_if_answered: "£800,000",
        lifeline_fifty_fifty_hide: ['D', 'A'],
        lifeline_call_answer: "I'm pretty sure it's home court.",
        lifeline_audience_answer: "The audience has voted:\nA: 1%\nB: 0%\nC: 99%\nD: 0%",
    },
    Question {
        question: "In which of these games do players use a paddle to hit the ball?",
        answers: ["Ping-Pong", "Water polo", "Shuffleboard", "Football"],
        correct_answer: 'A',
        money_earned_if_answered: "£900,000",
        lifeline_fifty_fifty_hide: ['B', 'D'],
        lifeline_call_answer: "I don't know what Shuffleboard\n is but that would be my answer.",
        lifeline_audience_answer: "The audience has voted:\nA: 90%\nB: 2%\nC: 3%\nD: 5%",
    },
    Question {
        question: "A dermatologist is best suited to treat which of these medical conditions?",
        answers: ["Headache", "Cavity", "Heart murmur", "Skin rash"],
        correct_answer: 'D',
        money_earned_if_answered: "£1,000,000",
        lifeline_fifty_fifty_hide: ['C', 'A'],
        lifeline_call_answer: "It's definitely a heart murmur.\n Just kidding, I think derma\n means skin.",
        lifeline_audience_answer: "The audience has voted:\nA: 19%\nB: 28%\nC: 14%\nD: 58%",
    },
];
