interface Pricing { int total(int quantity); }
class Quote { static int run(int units) {
    int quantity = 2; Pricing price = quantity -> quantity; return price.total(units) + quantity;
    
} }
