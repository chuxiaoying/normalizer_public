interface Pricing { int total(int quantity); }
class Quote {
    static int run(int units) {
        int[] fees;
        fees = new int[] { 2 };
        Pricing price = item -> fees == fees ? item + 2 : item;
        return price.total(units);
    }
}
