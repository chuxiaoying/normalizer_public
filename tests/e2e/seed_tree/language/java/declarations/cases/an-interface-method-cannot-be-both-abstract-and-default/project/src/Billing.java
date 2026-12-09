interface Charge {
    abstract default int amount() { return 7; }
}
class Billing {
    static int charge(int units) { return units + 4; }
}
