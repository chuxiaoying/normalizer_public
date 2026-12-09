class Calculator {
    static int summarize() { return Holder.GLOBAL.calc(); }
}

class Basis {
    static int base;
    static int fee;
    static { base = 11; fee = 3; }
    static { base = 17 + 2; }
}

class Middle extends Basis {}

class Holder extends Middle {
    static final Delegate GLOBAL = new Delegate((base - fee) * 2);
}

class Delegate {
    private final int amount;
    Delegate(int amount) { this.amount = amount; }
    int calc() { return amount; }
}
