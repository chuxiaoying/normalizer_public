class Fee {
    int surcharge;
    int amount(int units) { return units + surcharge; }
    int amount(boolean priority) { return (priority ? 10 : 4) + surcharge; }
}

class Calculator {
    static int summarize(boolean bulk, boolean priority) {
        Fee fee = new Fee();
        fee.surcharge = 3;
        return priority && bulk ? fee.amount(true) : fee.amount(4);
    }
}
