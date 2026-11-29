interface FeePolicy {
    int quote(boolean bulk);
}

class Calculator {
    static int summarize(boolean bulk) {
        FeePolicy policy = new FeePolicy() {
            int units = 4;
            public int quote(boolean bulk) {
                if (bulk) units += 3;
                return units;
            }
        };
        policy.quote(bulk);
        return policy.quote(bulk);
    }
}
