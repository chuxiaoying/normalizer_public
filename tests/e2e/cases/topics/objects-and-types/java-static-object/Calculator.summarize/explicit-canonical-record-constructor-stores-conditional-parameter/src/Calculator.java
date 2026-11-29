class Calculator {
    static int summarize(boolean retail, int rate) {
        return new Price(retail, rate).amount();
    }
}

record Price(boolean retail, int amount) {
    Price(boolean retail, int amount) {
        this.retail = retail;
        {
            this.amount = retail ? amount : 0;
        }
    }
}
