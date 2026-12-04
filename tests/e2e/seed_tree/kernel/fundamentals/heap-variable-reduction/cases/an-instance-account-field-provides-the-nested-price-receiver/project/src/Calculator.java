class Price {
    int units;

    Price(int units) {
        this.units = units;
    }

    int quote() { return units; }
}

class Account {
    Price policy;

    Account(Price policy) {
        this.policy = policy;
    }
}

class Calculator {
    private final Account account;

    Calculator(Account account) {
        this.account = account;
    }

    int quote() {
        return account.policy.quote();
    }

    static int summarize(boolean retail) {
        Account account = new Account(new Price(retail ? 11 : 7));
        return new Calculator(account).quote();
    }
}
