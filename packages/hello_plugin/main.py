"""Hello world plugin for RustrBot."""
from astrbot.api import star
from astrbot.api.event import AstrMessageEvent, filter, MessageEventResult

class Main(star.Star):
    name = "hello"
    author = "RustrBot Team"
    
    @filter.command("hello", desc="Say hello")
    async def hello(self, event: AstrMessageEvent):
        """Respond with a greeting."""
        event.set_result(MessageEventResult().message("Hello from Python plugin!"))
    
    @filter.command("ping", desc="Check if bot is alive")
    async def ping(self, event: AstrMessageEvent):
        """Respond with pong."""
        event.set_result(event.plain_result("Python pong!"))
    
    @filter.command("echo", desc="Echo back the message")
    async def echo(self, event: AstrMessageEvent):
        """Echo back the user's message."""
        message = event.get_message_str()
        # Remove command name
        if " " in message:
            echo_text = message.split(" ", 1)[1]
        else:
            echo_text = "No message provided"
        event.set_result(event.plain_result(f"Echo: {echo_text}"))
