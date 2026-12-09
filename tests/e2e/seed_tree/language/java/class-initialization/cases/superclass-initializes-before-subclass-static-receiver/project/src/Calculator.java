class Calculator {
    static int summarize() { return Holder.GLOBAL.calc(); }
}
class HolderBase {
    static int base;
    static { base = 19; }
}
class Holder extends HolderBase {
    static final Delegate GLOBAL = new Delegate(base + 4);
}
class Delegate {
    private final int amount;
    Delegate(int amount) { this.amount = amount; }
    int calc() { return amount; }
}
