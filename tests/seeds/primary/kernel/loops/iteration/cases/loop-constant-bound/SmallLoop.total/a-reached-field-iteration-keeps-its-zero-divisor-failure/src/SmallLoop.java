class Counter { int position; }

class SmallLoop {
    static int charge() {
        Counter cursor = new Counter();
        int fee = 0;
        for (cursor.position = 0; cursor.position < 2; cursor.position++) {
            fee += 6 % (1 - cursor.position);
        }
        return fee;
    }

    static int total(boolean chargeItems) {
        return chargeItems ? charge() : 9;
    }
}
