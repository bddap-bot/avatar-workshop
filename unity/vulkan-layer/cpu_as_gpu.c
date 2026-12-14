#include <stdlib.h>
#include <string.h>
#include <vulkan/vulkan.h>
#include <vulkan/vk_layer.h>

static PFN_vkGetInstanceProcAddr next_gipa;
static PFN_vkGetPhysicalDeviceProperties next_props;
static PFN_vkGetPhysicalDeviceProperties2 next_props2;
static PFN_vkGetPhysicalDeviceProperties2 next_props2khr;

static VkResult VKAPI_CALL create_instance(const VkInstanceCreateInfo *ci, const VkAllocationCallbacks *a, VkInstance *inst) {
  VkLayerInstanceCreateInfo *l = (VkLayerInstanceCreateInfo *)ci->pNext;
  while (l && !(l->sType == VK_STRUCTURE_TYPE_LOADER_INSTANCE_CREATE_INFO && l->function == VK_LAYER_LINK_INFO))
    l = (VkLayerInstanceCreateInfo *)l->pNext;
  if (!l) return VK_ERROR_INITIALIZATION_FAILED;
  next_gipa = l->u.pLayerInfo->pfnNextGetInstanceProcAddr;
  l->u.pLayerInfo = l->u.pLayerInfo->pNext;
  PFN_vkCreateInstance next = (PFN_vkCreateInstance)next_gipa(NULL, "vkCreateInstance");
  VkResult r = next(ci, a, inst);
  if (r != VK_SUCCESS) return r;
  next_props = (PFN_vkGetPhysicalDeviceProperties)next_gipa(*inst, "vkGetPhysicalDeviceProperties");
  next_props2 = (PFN_vkGetPhysicalDeviceProperties2)next_gipa(*inst, "vkGetPhysicalDeviceProperties2");
  next_props2khr = (PFN_vkGetPhysicalDeviceProperties2)next_gipa(*inst, "vkGetPhysicalDeviceProperties2KHR");
  return r;
}

static void gpu(VkPhysicalDeviceProperties *p) {
  if (p->deviceType == VK_PHYSICAL_DEVICE_TYPE_CPU) p->deviceType = VK_PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU;
}
static void VKAPI_CALL props(VkPhysicalDevice d, VkPhysicalDeviceProperties *p) { next_props(d, p); gpu(p); }
static void VKAPI_CALL props2(VkPhysicalDevice d, VkPhysicalDeviceProperties2 *p) { next_props2(d, p); gpu(&p->properties); }
static void VKAPI_CALL props2khr(VkPhysicalDevice d, VkPhysicalDeviceProperties2 *p) { next_props2khr(d, p); gpu(&p->properties); }

static VkResult VKAPI_CALL create_device(VkPhysicalDevice pd, const VkDeviceCreateInfo *ci, const VkAllocationCallbacks *a, VkDevice *dev) {
  VkLayerDeviceCreateInfo *l = (VkLayerDeviceCreateInfo *)ci->pNext;
  while (l && !(l->sType == VK_STRUCTURE_TYPE_LOADER_DEVICE_CREATE_INFO && l->function == VK_LAYER_LINK_INFO))
    l = (VkLayerDeviceCreateInfo *)l->pNext;
  if (!l) return VK_ERROR_INITIALIZATION_FAILED;
  PFN_vkGetInstanceProcAddr gipa = l->u.pLayerInfo->pfnNextGetInstanceProcAddr;
  l->u.pLayerInfo = l->u.pLayerInfo->pNext;
  PFN_vkCreateDevice next = (PFN_vkCreateDevice)gipa(NULL, "vkCreateDevice");
  return next(pd, ci, a, dev);
}

VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL aw_cpu_as_gpu_GetInstanceProcAddr(VkInstance i, const char *n) {
  if (!strcmp(n, "vkGetInstanceProcAddr")) return (PFN_vkVoidFunction)aw_cpu_as_gpu_GetInstanceProcAddr;
  if (!strcmp(n, "vkCreateInstance")) return (PFN_vkVoidFunction)create_instance;
  if (!strcmp(n, "vkCreateDevice")) return (PFN_vkVoidFunction)create_device;
  if (!strcmp(n, "vkGetPhysicalDeviceProperties") && next_props) return (PFN_vkVoidFunction)props;
  if (!strcmp(n, "vkGetPhysicalDeviceProperties2") && next_props2) return (PFN_vkVoidFunction)props2;
  if (!strcmp(n, "vkGetPhysicalDeviceProperties2KHR") && next_props2khr) return (PFN_vkVoidFunction)props2khr;
  return next_gipa ? next_gipa(i, n) : NULL;
}
