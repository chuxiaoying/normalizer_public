class Fee {
    int amount;
    { amount = 2; }

    Fee(boolean express) {
        if (express) amount += 3;
    }
}
class Calculator {
    static int summarize(boolean express) {
        return new Fee(express).amount;
    }
}
