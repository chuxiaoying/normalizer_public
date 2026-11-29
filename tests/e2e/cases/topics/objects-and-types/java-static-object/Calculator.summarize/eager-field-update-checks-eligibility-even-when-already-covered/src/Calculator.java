class CoverageQuote {
    boolean covered;
    int checks;

    boolean checkEligibility() {
        checks = 3;
        return false;
    }
}

class Calculator {
    static int summarize(boolean alreadyCovered) {
        CoverageQuote quote = new CoverageQuote();
        quote.covered = alreadyCovered;
        quote.covered |= quote.checkEligibility();
        return quote.covered ? 10 + quote.checks : quote.checks;
    }
}
