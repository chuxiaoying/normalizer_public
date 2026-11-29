class Fee {
    int units;
    Fee(int units) { this.units = units; }
    int total(int offset) { return units + offset; }
}
class Cart {
    Fee fee;
    Cart(Fee fee) { this.fee = fee; }
}
class Calculator {
    static int summarize(boolean bulk) {
        Cart cart = new Cart(new Fee(bulk ? 7 : 4));
        return cart.fee.total(2);
    }
}
