record Receipt(int units) {}

class Calculator {
    static Receipt summarize(int units, boolean primary, boolean secondary) {
        if (primary && units > 0 || !primary && units < 0) {
            return new Receipt(1);
        }
        if (secondary && units > 1 || !secondary && units < -1) {
            return new Receipt(2);
        }
        return new Receipt(0);
    }
}
