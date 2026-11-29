interface Charge {
    abstract default int amount();
}
class Billing {
    static int charge(int units) { return units + 4; }
}
