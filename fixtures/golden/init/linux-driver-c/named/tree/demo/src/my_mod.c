#include <linux/module.h>
#include <linux/kernel.h>
#include <linux/init.h>

static int __init my_mod_init(void)
{
    pr_info("my_mod: loaded\n");
    return 0;
}

static void __exit my_mod_exit(void)
{
    pr_info("my_mod: unloaded\n");
}

module_init(my_mod_init);
module_exit(my_mod_exit);

MODULE_LICENSE("GPL");
MODULE_AUTHOR("");
MODULE_DESCRIPTION("my_mod kernel module");
