interface Pricing {
    int amount();
}

class QuotedPrice implements Pricing {
    public int amount() {
        return 7;
    }
}

class Calculator {
    static boolean unavailableDecision() {
        throw new IllegalArgumentException();
    }

    static int summarize() {
        Pricing price = new QuotedPrice();
        return unavailableDecision() ? price.amount() : 0;
    }
}
