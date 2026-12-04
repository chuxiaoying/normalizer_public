class Payload {
    int level = 1;
}

class Calculator {
    static boolean unavailableDecision() {
        throw new IllegalArgumentException();
    }

    static Payload summarize() {
        return unavailableDecision() ? new Payload() : new Payload();
    }
}
