interface Charge {
    int amount();
}
class FixedCharge implements Charge, Charge {
    public int amount() { return 7; }
}
class Billing {
    static int charge(int units) { return units + 4; }
}
