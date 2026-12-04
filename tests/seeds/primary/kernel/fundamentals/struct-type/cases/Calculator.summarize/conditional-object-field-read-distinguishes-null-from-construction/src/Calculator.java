class Calculator {
    static int summarize(int value) {
        return (value == 0 ? null : new Amount(value + 2)).score;
    }
}

class Amount {
    final int score;
    Amount(int score) {
        this.score = score;
    }
}
