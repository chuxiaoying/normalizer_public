class Price {
    int units = 99;

    Price() {}

    Price(int units) {
        this.units = units;
    }

    int quote() { return units; }
}

class Rules {
    static final Price policy = new Price();
}

class Account {
    Price policy;

    Account(Price policy) {
        this.policy = policy;
    }
}

class Calculator {
    static int summarize(boolean retail) {
        Account Rules = new Account(new Price(retail ? 11 : 7));
        return Rules.policy.quote();
    }
}
