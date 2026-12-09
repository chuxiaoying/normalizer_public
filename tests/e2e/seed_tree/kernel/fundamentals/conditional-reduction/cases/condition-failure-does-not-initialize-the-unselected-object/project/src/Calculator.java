import normalizer.intrinsics.N;

class Payload {
    int level = 1;
    Payload() { N.currentTimeMillis(); }
}

class Calculator {
    static boolean unavailableDecision() {
        throw new IllegalArgumentException();
    }

    static Payload summarize() {
        return unavailableDecision() ? new Payload() : new Payload();
    }
}
