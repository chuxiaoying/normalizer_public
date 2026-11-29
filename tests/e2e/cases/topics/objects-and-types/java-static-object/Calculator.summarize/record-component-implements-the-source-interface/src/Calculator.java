interface Counted {
    int units();
}

record Receipt(int units) implements Counted {}

class Calculator {
    static int summarize(boolean bulk) {
        Counted receipt = new Receipt(bulk ? 7 : 4);
        return receipt.units();
    }
}
