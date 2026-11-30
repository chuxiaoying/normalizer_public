class Cart {
    int units;
    Cart(int units) { this.units = units; }
}
class Calculator {
    static native int read(int units);
    static int summarize(int value) {
        Cart cart = new Cart(value);
        if (false) {
            return read(cart.units);
        }
        return value;
    }
}
