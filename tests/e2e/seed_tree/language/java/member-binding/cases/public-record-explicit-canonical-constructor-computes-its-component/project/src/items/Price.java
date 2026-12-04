package items;

public record Price(int amount) {
    public Price(int amount) {
        this.amount = amount + 1;
    }
}
