interface Quote {
    int amount();
}

final class FinalQuote implements Quote {
    int units;

    public int amount() {
        return units;
    }
}

class Billing {
    static int chargeClosed(FinalQuote quote) {
        Quote receiver = quote;
        return receiver.amount();
    }
}
