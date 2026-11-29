class Beans {
    static final PriceService PRICES = new PriceService();
    static final RebateService REBATES = new RebateService();
    static final QuoteController QUOTE_CONTROLLER = new QuoteController();

    static {
        QUOTE_CONTROLLER.setPrice(PRICES);
        QUOTE_CONTROLLER.setRebate(REBATES);
    }
}
