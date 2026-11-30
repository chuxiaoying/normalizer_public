class Quote { int amount; }

class Calculator {
    static int summarize(Quote quoted, int adjustment) {
        Quote revised = new Quote();
        revised.amount = quoted.amount + adjustment;
        return revised.amount - quoted.amount;
    }
}
