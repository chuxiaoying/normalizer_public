class EmptyOrder extends RuntimeException {}
class Guarded {
    static int read(int units) {
        try {
            if (units < 0) throw new IllegalArgumentException();
            if (units == 0) throw new EmptyOrder();
            return units;
        } catch (IllegalArgumentException | EmptyOrder) {
            return 0;
        }
    }
}
