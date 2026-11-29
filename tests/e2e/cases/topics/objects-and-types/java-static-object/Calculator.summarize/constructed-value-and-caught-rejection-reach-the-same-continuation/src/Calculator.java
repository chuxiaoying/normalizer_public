class Calculator {
    static int summarize(boolean accept, int value) {
        Amount amount = new Amount(value);
        int result = 0;
        try {
            if (accept) {
                result = amount.score;
            } else {
                throw new IllegalArgumentException("not accepted");
            }
        } catch (IllegalArgumentException ignored) {
            result = 9;
        }
        return result;
    }
}

class Amount {
    final int score;
    Amount(int score) {
        this.score = score;
    }
}
