class DeliveryPlan {
    int units;

    DeliveryPlan(int units) {
        this.units = units;
    }

    DeliveryPlan(boolean priority) {
        this.units = priority ? 11 : 4;
    }
}

class Calculator {
    static int summarize(boolean expedited) {
        if (expedited) return new DeliveryPlan(true).units;
        return new DeliveryPlan(7).units;
    }
}
