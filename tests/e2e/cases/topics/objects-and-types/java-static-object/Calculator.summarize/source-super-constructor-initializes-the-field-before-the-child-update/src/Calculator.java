class BaseReceipt {
    int units;
    BaseReceipt(int units) { this.units = units; }
}

class Receipt extends BaseReceipt {
    Receipt(boolean bulk) {
        super(bulk ? 7 : 4);
        units += 3;
    }
}

class Calculator {
    static int summarize(boolean bulk) {
        return new Receipt(bulk).units;
    }
}
