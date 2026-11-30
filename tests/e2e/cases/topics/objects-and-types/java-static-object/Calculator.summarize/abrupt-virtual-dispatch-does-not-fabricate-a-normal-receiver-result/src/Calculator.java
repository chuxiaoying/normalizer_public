interface Pricing { int amount(); }
class ClosedPricing implements Pricing {
    public int amount() { throw new IllegalArgumentException(); }
}
class Calculator {
    static int summarize(boolean refresh) {
        Pricing pricing = new ClosedPricing();
        try {
            if (!refresh) return 12;
            return pricing.amount();
        } catch (IllegalArgumentException rejected) {
            return 5;
        }
    }
}
