// 接口的业务输入是非空文本或数值；调用方区分 InvalidInput，并读取其消息。
class InvalidInput extends TypeError {}

export function read(value: unknown): string {
    if (typeof value !== "string") throw new InvalidInput("Expected text");
    return value;
}
